#!/usr/bin/env python3
"""Nebula evaluation between two real machines over a real network.

This is the two-machine version of eval/large-files.sh and the delta
evaluation. Run it on one machine (here, the Mac), naming the other machine,
which it drives over SSH:

    eval/network.py run user@ubuntu-laptop
    eval/network.py run user@ubuntu-laptop --label wifi --quick

Both machines need this repository at the same commit and Python 3; the
other machine's copy lives at --remote-dir (default ~/nebula). It measures,
in both directions unless told otherwise:

  * the network itself: round-trip time and raw TCP throughput, with no
    Nebula involved, as a baseline;
  * large files (default 1, 100 and 1024 MiB, 3 runs each): time until the
    receiver's copy is complete, throughput, peak memory on both machines,
    and a SHA-256 check that the copy is identical;
  * delta sync: 1-byte edit, 1-byte insert, 1 MiB append on a 100 MiB
    file, with the file data the receiver fetched and the bytes that
    actually arrived on its network interface;
  * small files: time from creating a 1 KiB file to it arriving;
  * resume: the receiver is killed (kill -9) halfway through the largest
    file and restarted.

Every time is measured on the receiving machine's own clock, so the two
clocks never need to agree. Each test pairs two throwaway devices whose
state lives in ~/.cache/nebula-net-eval, on ports 17911/17912 (sync),
17979 (pairing) and 17990 (raw TCP), so it doesn't touch your real Nebula
setup and can run while the app is open. The sending machine must accept
incoming connections on those ports.

Results go to docs/evaluation/network-<label>.md (summary), .csv (every
run) and .json (everything, including the machine details).

`eval/network.py run local` runs the whole thing on this machine over
loopback, to check the script itself.

The `node` subcommands are the half that runs on each machine; the `run`
command calls them, locally or over SSH.
"""

import argparse
import csv
import datetime
import hashlib
import json
import os
import re
import shlex
import shutil
import signal
import socket
import statistics
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
NEBULA = REPO / "target" / "release" / "nebula"
WORK = Path(os.environ.get("NEBULA_EVAL_WORK", Path.home() / ".cache" / "nebula-net-eval"))

SENDER_PORT = 17911
RECEIVER_PORT = 17912
PAIR_PORT = 17979
RAW_PORT = 17990
MIB = 1024 * 1024
LABEL = "eval"  # the synced folder's name on both devices


# ---------------------------------------------------------------- helpers


def log(msg):
    print(msg, file=sys.stderr, flush=True)


def emit(**kv):
    """A node subcommand's result: one JSON line, always the last on stdout."""
    print(json.dumps(kv), flush=True)


def run_cmd(cmd, timeout=None):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, timeout=timeout).stdout


def try_cmd(cmd):
    try:
        return run_cmd(cmd, timeout=20)
    except (OSError, subprocess.SubprocessError):
        return ""


def nebula(home, *args, timeout=60):
    try:
        return run_cmd([str(NEBULA), "--home", str(home), *args], timeout=timeout)
    except subprocess.CalledProcessError as e:
        sys.exit(f"nebula {' '.join(args)} failed:\n{e.stderr}")


def spawn(cmd, logfile):
    """Starts a process that outlives this one (and the SSH call)."""
    out = open(logfile, "ab")
    return subprocess.Popen(
        cmd, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True
    ).pid


def alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    # A child of this process that exited stays a zombie until reaped.
    try:
        done, _ = os.waitpid(pid, os.WNOHANG)
        return done == 0
    except ChildProcessError:
        return True


def stop_pid(pid, sig=signal.SIGTERM, wait=10.0):
    try:
        os.kill(pid, sig)
    except ProcessLookupError:
        return
    deadline = time.time() + wait
    while alive(pid) and time.time() < deadline:
        time.sleep(0.05)
    if alive(pid):
        os.kill(pid, signal.SIGKILL)


def rss_kib(pid):
    out = try_cmd(["ps", "-o", "rss=", "-p", str(pid)]).strip()
    return int(out) if out.isdigit() else 0


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while block := f.read(4 * MIB):
            h.update(block)
    return h.hexdigest()


def write_random(path, mib):
    with open(path, "wb") as f:
        for _ in range(mib):
            f.write(os.urandom(MIB))


def iface_for(ip):
    if sys.platform == "darwin":
        m = re.search(r"interface:\s*(\S+)", try_cmd(["route", "-n", "get", ip]))
    else:
        m = re.search(r"\bdev\s+(\S+)", try_cmd(["ip", "route", "get", ip]))
    return m.group(1) if m else None


def rx_bytes(iface):
    """Bytes received on a network interface so far (all traffic)."""
    if not iface:
        return None
    if sys.platform == "darwin":
        lines = try_cmd(["netstat", "-ibn", "-I", iface]).splitlines()
        if not lines:
            return None
        hdr = lines[0].split()
        if "Ibytes" not in hdr:
            return None
        from_right = len(hdr) - hdr.index("Ibytes")
        for line in lines[1:]:
            if "<Link#" in line:  # the interface's own counters
                fields = line.split()
                return int(fields[-from_right])
        return None
    try:
        return int(Path(f"/sys/class/net/{iface}/statistics/rx_bytes").read_text())
    except OSError:
        return None


class Role:
    """One throwaway Nebula device: its home, synced folder and log."""

    def __init__(self, name):
        self.dir = WORK / name
        self.home = self.dir / "home"
        self.folder = self.dir / "folder"
        self.log = self.dir / "run.log"

    def fresh(self):
        self.stop_all()
        shutil.rmtree(self.dir, ignore_errors=True)
        self.folder.mkdir(parents=True)
        (self.dir / "tmp").mkdir()

    def save_pid(self, what, pid):
        (self.dir / f"{what}.pid").write_text(str(pid))

    def pid(self, what):
        try:
            return int((self.dir / f"{what}.pid").read_text())
        except (OSError, ValueError):
            return None

    def stop(self, what, sig=signal.SIGTERM):
        pid = self.pid(what)
        if pid:
            stop_pid(pid, sig)
            (self.dir / f"{what}.pid").unlink(missing_ok=True)

    def stop_all(self):
        if self.dir.exists():
            for f in self.dir.glob("*.pid"):
                self.stop(f.stem)

    def start_daemon(self, port, connect=None):
        cmd = [str(NEBULA), "--home", str(self.home), "run", "--port", str(port)]
        if connect:
            cmd += ["--connect", connect]
        pid = spawn(cmd, self.log)
        self.save_pid("daemon", pid)
        return pid

    def log_text(self):
        try:
            return self.log.read_text(errors="replace")
        except OSError:
            return ""


SENDER = Role("sender")
RECEIVER = Role("receiver")


def updated_re(fname):
    return re.compile(
        re.escape(fname) + r": updated from the other device \((\d+) of (\d+) bytes transferred\)"
    )


# ------------------------------------------------- node: runs on each machine


def node_info(_a):
    if sys.platform == "darwin":
        os_name = "macOS " + try_cmd(["sw_vers", "-productVersion"]).strip()
        cpu = try_cmd(["sysctl", "-n", "machdep.cpu.brand_string"]).strip()
        ram = int(try_cmd(["sysctl", "-n", "hw.memsize"]).strip() or 0) / 2**30
    else:
        rel = {}
        for line in Path("/etc/os-release").read_text().splitlines():
            k, _, v = line.partition("=")
            rel[k] = v.strip('"')
        os_name = rel.get("PRETTY_NAME", "Linux")
        cpu = next(
            (l.split(":", 1)[1].strip() for l in Path("/proc/cpuinfo").read_text().splitlines()
             if l.startswith("model name")),
            os.uname().machine,
        )
        mem = re.search(r"MemTotal:\s+(\d+)", Path("/proc/meminfo").read_text())
        ram = int(mem.group(1)) / 2**20 if mem else 0
    commit = try_cmd(["git", "-C", str(REPO), "rev-parse", "--short", "HEAD"]).strip()
    emit(os=os_name, short=os_name.split()[0], cpu=cpu, ram_gib=round(ram),
         kernel=f"{os.uname().sysname} {os.uname().release}", commit=commit,
         nebula=try_cmd([str(NEBULA), "--version"]).strip())


def node_link(a):
    iface = iface_for(a.peer_ip)
    kind, rate = "unknown", None
    if iface and iface.startswith("lo"):
        kind = "loopback"
    elif sys.platform == "darwin" and iface:
        ports = try_cmd(["networksetup", "-listallhardwareports"])
        m = re.search(r"Hardware Port: (.+)\nDevice: " + re.escape(iface) + r"\n", ports)
        kind = m.group(1) if m else "unknown"
        if "Wi-Fi" in kind:
            air = try_cmd(["system_profiler", "SPAirPortDataType"])
            cur = air.split("Current Network Information:", 1)[-1]
            phy = re.search(r"PHY Mode: (\S+)", cur)
            tx = re.search(r"Transmit Rate: (\d+)", cur)
            ch = re.search(r"Channel: ([^\n]+)", cur)
            rate = ", ".join(x for x in [
                phy and phy.group(1), ch and "channel " + ch.group(1).strip(),
                tx and tx.group(1) + " Mbit/s link"] if x)
    elif iface:
        if Path(f"/sys/class/net/{iface}/wireless").exists():
            kind = "Wi-Fi"
            m = re.search(r"tx bitrate:\s*([\d.]+ \S+)", try_cmd(["iw", "dev", iface, "link"]))
            rate = m.group(1) + " link" if m else None
        else:
            kind = "Ethernet"
            speed = try_cmd(["cat", f"/sys/class/net/{iface}/speed"]).strip()
            rate = f"{speed} Mbit/s link" if speed.isdigit() else None
    emit(iface=iface, kind=kind, rate=rate)


def node_cleanup(_a):
    SENDER.stop_all()
    RECEIVER.stop_all()
    emit()


def node_prep_sender(a):
    """Starts showing a pairing code for the receiver to join."""
    s = SENDER
    s.fresh()
    nebula(s.home, "name", "Eval sender")
    pair_log = s.dir / "pair.log"
    s.save_pid("pair", spawn([str(NEBULA), "--home", str(s.home), "pair", "--port", str(PAIR_PORT)],
                             pair_log))
    deadline = time.time() + 20
    while time.time() < deadline:
        text = pair_log.read_text(errors="replace") if pair_log.exists() else ""
        if f"port {PAIR_PORT} is unavailable" in text:
            sys.exit(f"port {PAIR_PORT} is busy on the sender; is another pairing open?")
        m = re.search(r"Pairing code:\s+(\S+)", text)
        if m:
            emit(code=m.group(1))
            return
        time.sleep(0.1)
    sys.exit(f"no pairing code appeared:\n{pair_log.read_text(errors='replace')}")


def node_prep_receiver(a):
    r = RECEIVER
    r.fresh()
    nebula(r.home, "name", "Eval receiver")
    nebula(r.home, "pair", a.code, "--addr", f"{a.sender_ip}:{PAIR_PORT}", timeout=60)
    nebula(r.home, "add", str(r.folder), "--as", LABEL)
    emit()


def node_start_sender(a):
    """Finishes pairing, writes the test file and starts the daemon."""
    s = SENDER
    pid = s.pid("pair")
    deadline = time.time() + 30
    while pid and alive(pid) and time.time() < deadline:
        time.sleep(0.05)
    if "Paired with" not in (s.dir / "pair.log").read_text(errors="replace"):
        sys.exit("pairing did not complete on the sender")
    nebula(s.home, "add", str(s.folder), "--as", LABEL)
    path = s.folder / a.file
    write_random(path, a.mib)
    digest = sha256(path)
    s.start_daemon(SENDER_PORT)
    # Wait until it has indexed the file, so indexing isn't timed.
    added = re.compile(r'"' + LABEL + r'": [1-9]\d* added')
    deadline = time.time() + 600
    while not added.search(s.log_text()):
        if time.time() > deadline or not alive(s.pid("daemon")):
            sys.exit("the sender did not index the file:\n" + s.log_text()[-2000:])
        time.sleep(0.1)
    s.save_pid("sampler", spawn([sys.executable, __file__, "node", "sample", str(s.pid("daemon")),
                                 str(s.dir / "peak")], os.devnull))
    emit(sha256=digest)


def node_sample(a):
    """Records the peak memory of a process until it exits."""
    peak = 0
    while alive(a.pid):
        r = rss_kib(a.pid)
        if r > peak:
            peak = r
            Path(a.out).write_text(str(peak))
        time.sleep(0.1)


def node_stop_sender(_a):
    s = SENDER
    s.stop("daemon")
    s.stop("sampler")
    try:
        peak = int((s.dir / "peak").read_text())
    except (OSError, ValueError):
        peak = 0
    emit(peak_kib=peak)


def node_stop_receiver(_a):
    RECEIVER.stop("daemon")
    emit()


def partial_size(folder):
    sizes = [p.stat().st_size for p in folder.glob(".nebula-tmp-*") if p.is_file()]
    return max(sizes, default=0)


def node_receive(a):
    """Starts the receiving daemon and times how long until the file is
    complete. With --kill-at-half, kills it with SIGKILL once half the file
    is on disk, restarts it, and times the resumed part."""
    r = RECEIVER
    connect = f"{a.sender_ip}:{SENDER_PORT}"
    pattern = updated_re(a.file)
    target = r.folder / a.file
    iface = iface_for(a.sender_ip)
    result = {}
    peak = 0

    pid = r.start_daemon(RECEIVER_PORT, connect)
    t0 = time.time()
    rx0 = rx_bytes(iface)

    if a.kill_at_half:
        deadline = time.time() + 900
        while True:
            if target.exists():
                r.stop("daemon")
                emit(skipped=True)
                return
            if time.time() > deadline:
                sys.exit("the transfer did not reach half way in 15 minutes")
            if partial_size(r.folder) >= a.size // 2:
                break
            time.sleep(0.02)
        os.kill(pid, signal.SIGKILL)
        while alive(pid):
            time.sleep(0.02)
        result["killed_after_s"] = time.time() - t0
        result["kept_bytes"] = partial_size(r.folder)
        pid = r.start_daemon(RECEIVER_PORT, connect)
        t0 = time.time()
        rx0 = rx_bytes(iface)

    deadline = time.time() + 1800
    while True:
        m = pattern.search(r.log_text())
        if m:
            break
        if time.time() > deadline:
            sys.exit("the receiver did not finish within 30 minutes:\n" + r.log_text()[-2000:])
        if not alive(pid):
            sys.exit("the receiving daemon stopped:\n" + r.log_text()[-2000:])
        peak = max(peak, rss_kib(pid))
        time.sleep(0.05)
    elapsed = time.time() - t0
    rx1 = rx_bytes(iface)

    if a.kill_at_half:
        res = re.findall(r"resuming; (\d+) of (\d+) chunks", r.log_text())
        result["resumed_chunks"] = [int(x) for x in res[-1]] if res else None
    if not a.keep:
        r.stop("daemon")
    emit(elapsed=elapsed, peak_kib=peak, transferred=int(m.group(1)), size=int(m.group(2)),
         wire_rx=(rx1 - rx0) if rx0 is not None and rx1 is not None else None,
         sha256=sha256(target), **result)


def node_wait_update(a):
    """Says it is ready, then waits for `file` to arrive (again)."""
    r = RECEIVER
    pattern = updated_re(a.file)
    before = len(pattern.findall(r.log_text()))
    iface = iface_for(a.sender_ip)
    rx0 = rx_bytes(iface)
    t0 = time.time()
    emit(ready=True)
    deadline = t0 + 300
    while True:
        found = pattern.findall(r.log_text())
        if len(found) > before:
            break
        if time.time() > deadline:
            sys.exit(f"{a.file} did not arrive within 5 minutes")
        time.sleep(0.01)
    elapsed = time.time() - t0
    rx1 = rx_bytes(iface)
    transferred, size = found[-1]
    emit(elapsed=elapsed, transferred=int(transferred), size=int(size),
         wire_rx=(rx1 - rx0) if rx0 is not None and rx1 is not None else None)


def node_edit(a):
    """Changes a file in the sender's folder the way an app would."""
    s = SENDER
    path = s.folder / a.file
    tmp = s.dir / "tmp" / a.file
    if a.kind == "overwrite-byte":
        with open(path, "r+b") as f:
            mid = path.stat().st_size // 2
            f.seek(mid)
            b = f.read(1)
            f.seek(mid)
            f.write(bytes([b[0] ^ 0xFF]))
    elif a.kind == "insert-byte":
        tmp.write_bytes(b"\x00" + path.read_bytes())
        os.replace(tmp, path)
    elif a.kind == "append-mib":
        with open(path, "ab") as f:
            f.write(os.urandom(MIB))
    elif a.kind == "new-small":
        tmp.write_bytes(os.urandom(1024))
        os.replace(tmp, path)
    else:
        sys.exit(f"unknown edit {a.kind}")
    emit()


def node_tcp_serve(a):
    """Listens once on RAW_PORT and sends `mib` MiB to whoever connects."""
    ready = SENDER.dir / "raw.ready"
    SENDER.dir.mkdir(parents=True, exist_ok=True)
    ready.unlink(missing_ok=True)
    SENDER.save_pid("raw", spawn([sys.executable, __file__, "node", "_raw-server", str(a.mib)],
                                 os.devnull))
    deadline = time.time() + 10
    while not ready.exists():
        if time.time() > deadline:
            sys.exit(f"could not listen on port {RAW_PORT}")
        time.sleep(0.05)
    emit()


def node_raw_server(a):
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("0.0.0.0", RAW_PORT))
    srv.listen(1)
    srv.settimeout(60)
    (SENDER.dir / "raw.ready").write_text("")
    block = os.urandom(MIB)
    conn, _ = srv.accept()
    with conn:
        for _ in range(a.mib):
            conn.sendall(block)
    srv.close()


def node_tcp_fetch(a):
    t0 = time.time()
    total = 0
    with socket.create_connection((a.sender_ip, RAW_PORT), timeout=15) as c:
        c.settimeout(60)
        while chunk := c.recv(1 << 20):
            total += len(chunk)
    emit(elapsed=time.time() - t0, bytes=total)


# --------------------------------------------- run: drives both machines


def remote_path(p):
    p = str(p)
    if p == "~":
        return '"$HOME"'
    if p.startswith("~/"):
        return '"$HOME"/' + shlex.quote(p[2:])
    return shlex.quote(p)


class Machine:
    """This machine, or one reached over SSH, running `node` subcommands."""

    def __init__(self, ssh=None, repo=None, work=None):
        self.ssh = ssh
        self.repo = repo
        self.work = work
        if ssh:
            ctl = Path.home() / ".ssh" / "nebula-eval-%C"
            self.ssh_opts = ["-o", "ControlMaster=auto", "-o", f"ControlPath={ctl}",
                             "-o", "ControlPersist=15m", "-o", "ServerAliveInterval=15"]

    def shell(self, script):
        """The argv to run a shell snippet in the repo on this machine."""
        if self.ssh:
            return ["ssh", *self.ssh_opts, self.ssh,
                    f'. "$HOME/.cargo/env" 2>/dev/null; cd {remote_path(self.repo)} && {script}']
        return ["sh", "-c", f"cd {shlex.quote(str(REPO))} && {script}"]

    def node_argv(self, args):
        env = f"NEBULA_EVAL_WORK={shlex.quote(str(self.work))} " if self.work else ""
        cmd = " ".join(shlex.quote(str(x)) for x in args)
        return self.shell(f"{env}python3 eval/network.py node {cmd}")

    def node(self, *args, timeout=3600):
        p = subprocess.run(self.node_argv(args), capture_output=True, text=True, timeout=timeout)
        if p.returncode != 0:
            where = self.ssh or "this machine"
            raise SystemExit(f"`node {' '.join(map(str, args))}` failed on {where}:\n"
                             f"{p.stderr.strip()}")
        return json.loads(p.stdout.strip().splitlines()[-1])

    def node_bg(self, *args):
        """Starts a node command and returns once it says it is ready."""
        p = subprocess.Popen(self.node_argv(args), stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                             text=True)
        line = p.stdout.readline()
        if not line or not json.loads(line).get("ready"):
            raise SystemExit(f"`node {' '.join(args)}` failed:\n{p.stderr.read()}")
        return p

    @staticmethod
    def finish(p):
        out, err = p.communicate(timeout=600)
        if p.returncode != 0:
            raise SystemExit(f"waiting failed:\n{err.strip()}")
        return json.loads(out.strip().splitlines()[-1])


def median(xs):
    return statistics.median(xs) if xs else None


def fmt_bytes(n):
    if n is None:
        return "n/a"
    for unit, size in (("GiB", 2**30), ("MiB", 2**20), ("KiB", 2**10)):
        if n >= size:
            return f"{n / size:.1f} {unit}"
    return f"{n} B"


def fmt_size(mib):
    return f"{mib} MiB" if mib < 1024 else f"{mib / 1024:g} GiB"


def ping(ip):
    out = try_cmd(["ping", "-c", "10", ip])
    m = re.search(r"= ([\d.]+)/([\d.]+)/([\d.]+)", out)
    loss = re.search(r"([\d.]+)% packet loss", out)
    if not m:
        return None
    return {"min_ms": float(m.group(1)), "avg_ms": float(m.group(2)), "max_ms": float(m.group(3)),
            "loss_pct": float(loss.group(1)) if loss else None}


def setup_pair(snd, rcv, snd_ip):
    code = snd.node("prep-sender")["code"]
    rcv.node("prep-receiver", code, snd_ip)


def cmd_run(a):
    local_test = a.host == "local"
    here = Machine()
    if local_test:
        there = Machine(work=WORK / "peer")
        here_ip = there_ip = "127.0.0.1"
    else:
        there = Machine(ssh=a.host, repo=a.remote_dir)

    log("== checking both machines")
    if not local_test:
        try:
            conn = run_cmd(there.shell('echo "$SSH_CONNECTION"'), timeout=60).split()
        except subprocess.CalledProcessError as e:
            sys.exit(f"could not reach {a.host} over SSH, or {a.remote_dir} is missing there:\n"
                     f"{e.stderr}")
        here_ip, there_ip = conn[0], conn[2]
        log(f"   this machine is {here_ip} to it; it is {there_ip}")
    if not a.no_build:
        log("== building nebula (release) on both machines")
        subprocess.run(here.shell("cargo build -q --release -p nebula-cli"), check=True)
        if not local_test:
            subprocess.run(there.shell("cargo build -q --release -p nebula-cli"), check=True)
    for m in (here, there):
        m.node("cleanup")
    info = {"here": here.node("info"), "there": there.node("info")}
    if info["here"]["commit"] != info["there"]["commit"]:
        log(f"   WARNING: different commits ({info['here']['commit']} here, "
            f"{info['there']['commit']} there); results may not be comparable")
    link = {"here": here.node("link", there_ip), "there": there.node("link", here_ip)}
    log("== measuring round-trip time (10 pings)")
    rtt = ping(there_ip)

    name = {"here": info["here"]["short"], "there": info["there"]["short"]}
    if name["here"] == name["there"]:
        name = {"here": f"{name['here']} (this machine)", "there": f"{name['there']} (other)"}
    directions = []
    if "push" in a.directions:
        directions.append(("push", here, there, here_ip, f"{name['here']} → {name['there']}"))
    if "pull" in a.directions:
        directions.append(("pull", there, here, there_ip, f"{name['there']} → {name['here']}"))

    runs = []  # every measurement, for the CSV
    results = {"info": info, "link": link, "rtt": rtt, "directions": {}}
    try:
        for key, snd, rcv, snd_ip, title in directions:
            d = results["directions"][key] = {"title": title}

            log(f"== {title}: raw TCP baseline, {a.runs} × {a.raw_mib} MiB")
            raw = []
            for i in range(a.runs):
                snd.node("tcp-serve", a.raw_mib)
                try:
                    r = rcv.node("tcp-fetch", snd_ip, timeout=600)
                except SystemExit as e:
                    sys.exit(f"{e}\n\nThe receiving machine could not connect to the sender on "
                             f"port {RAW_PORT}. Allow incoming connections on ports "
                             f"{SENDER_PORT}, {PAIR_PORT} and {RAW_PORT} on the sender "
                             "(e.g. `sudo ufw allow 17900:17999/tcp` on Ubuntu).")
                mibs = r["bytes"] / MIB / r["elapsed"]
                raw.append(mibs)
                runs.append({"direction": title, "test": "raw-tcp", "size_mib": a.raw_mib,
                             "run": i + 1, "seconds": r["elapsed"], "mib_per_s": mibs})
                log(f"   run {i + 1}: {mibs:.1f} MiB/s")
            d["raw_mib_s"] = median(raw)

            d["sizes"] = []
            for mib in a.sizes:
                rows = []
                for i in range(a.runs):
                    log(f"== {title}: {fmt_size(mib)}, run {i + 1} of {a.runs}")
                    setup_pair(snd, rcv, snd_ip)
                    digest = snd.node("start-sender", mib, "data.bin")["sha256"]
                    r = rcv.node("receive", snd_ip, "data.bin")
                    s = snd.node("stop-sender")
                    ok = r["sha256"] == digest
                    row = {"direction": title, "test": "transfer", "size_mib": mib, "run": i + 1,
                           "seconds": r["elapsed"], "mib_per_s": mib / r["elapsed"],
                           "transferred_bytes": r["transferred"], "wire_rx_bytes": r["wire_rx"],
                           "peak_sender_mib": s["peak_kib"] / 1024,
                           "peak_receiver_mib": r["peak_kib"] / 1024, "identical": ok}
                    rows.append(row)
                    runs.append(row)
                    log(f"   {r['elapsed']:.2f} s, {row['mib_per_s']:.1f} MiB/s, "
                        f"{'identical' if ok else 'COPY DIFFERS'}")
                    if not ok:
                        log("   WARNING: the received copy differs from the original")
                d["sizes"].append({
                    "mib": mib, "runs": len(rows),
                    "seconds": median([x["seconds"] for x in rows]),
                    "mib_per_s": median([x["mib_per_s"] for x in rows]),
                    "mib_per_s_min": min(x["mib_per_s"] for x in rows),
                    "mib_per_s_max": max(x["mib_per_s"] for x in rows),
                    "peak_sender_mib": max(x["peak_sender_mib"] for x in rows),
                    "peak_receiver_mib": max(x["peak_receiver_mib"] for x in rows),
                    "identical": all(x["identical"] for x in rows),
                })

            log(f"== {title}: delta sync on a {a.delta_mib} MiB file")
            setup_pair(snd, rcv, snd_ip)
            snd.node("start-sender", a.delta_mib, "delta.bin")
            rcv.node("receive", snd_ip, "delta.bin", "--keep")
            d["delta"] = []
            for kind, what in (("overwrite-byte", "Overwrite 1 byte in the middle"),
                               ("insert-byte", "Insert 1 byte at the start"),
                               ("append-mib", "Append 1 MiB at the end")):
                w = rcv.node_bg("wait-update", snd_ip, "delta.bin")
                snd.node("edit", "delta.bin", kind)
                r = Machine.finish(w)
                d["delta"].append({"change": what, **r})
                runs.append({"direction": title, "test": f"delta:{kind}", "size_mib": a.delta_mib,
                             "run": 1, "seconds": r["elapsed"],
                             "transferred_bytes": r["transferred"],
                             "wire_rx_bytes": r["wire_rx"]})
                log(f"   {what}: {fmt_bytes(r['transferred'])} fetched, "
                    f"{fmt_bytes(r['wire_rx'])} on the wire, arrived in {r['elapsed']:.2f} s")

            log(f"== {title}: {a.small} new 1 KiB files, one at a time")
            small = []
            for i in range(a.small):
                fname = f"small-{i + 1}.txt"
                w = rcv.node_bg("wait-update", snd_ip, fname)
                snd.node("edit", fname, "new-small")
                r = Machine.finish(w)
                small.append(r["elapsed"])
                runs.append({"direction": title, "test": "small-file", "size_mib": 0, "run": i + 1,
                             "seconds": r["elapsed"], "transferred_bytes": r["transferred"],
                             "wire_rx_bytes": r["wire_rx"]})
            d["small_s"] = small
            log(f"   median {median(small):.2f} s")
            snd.node("stop-sender")
            rcv.node("stop-receiver")

            if not a.no_resume:
                mib = max(a.sizes)
                log(f"== {title}: resume after kill -9 halfway through {fmt_size(mib)}")
                setup_pair(snd, rcv, snd_ip)
                digest = snd.node("start-sender", mib, "resume.bin")["sha256"]
                r = rcv.node("receive", snd_ip, "resume.bin", "--kill-at-half",
                             "--size", mib * MIB)
                snd.node("stop-sender")
                if r.get("skipped"):
                    d["resume"] = {"skipped": True, "mib": mib}
                    log("   skipped: the file finished before it could be interrupted")
                else:
                    r["identical"] = r["sha256"] == digest
                    d["resume"] = {"mib": mib, **r}
                    runs.append({"direction": title, "test": "resume", "size_mib": mib, "run": 1,
                                 "seconds": r["elapsed"], "transferred_bytes": r["transferred"],
                                 "wire_rx_bytes": r["wire_rx"], "identical": r["identical"]})
                    log(f"   killed with {fmt_bytes(r['kept_bytes'])} on disk; finished "
                        f"{r['elapsed']:.2f} s after restarting, fetching "
                        f"{fmt_bytes(r['transferred'])}")
    finally:
        for m in (here, there):
            try:
                m.node("cleanup", timeout=60)
            except (SystemExit, subprocess.SubprocessError):
                pass

    label = a.label or datetime.datetime.now().strftime("%Y%m%d-%H%M")
    out = REPO / "docs" / "evaluation" / f"network-{label}"
    out.with_suffix(".json").write_text(json.dumps({**results, "runs": runs}, indent=2) + "\n")
    with open(out.with_suffix(".csv"), "w", newline="") as f:
        cols = ["direction", "test", "size_mib", "run", "seconds", "mib_per_s",
                "transferred_bytes", "wire_rx_bytes", "peak_sender_mib", "peak_receiver_mib",
                "identical"]
        w = csv.DictWriter(f, fieldnames=cols)
        w.writeheader()
        for row in runs:
            w.writerow({k: (f"{v:.4f}" if isinstance(v, float) else v) for k, v in row.items()})
    out.with_suffix(".md").write_text(report(results, a, label, name))
    log(f"== done: {out.relative_to(REPO)}.md, .csv and .json")


def report(res, a, label, name):
    info, link, rtt = res["info"], res["link"], res["rtt"]
    L = []
    p = L.append
    p(f"# Nebula evaluation: two machines over a real network ({label})")
    p("")
    p(f"Generated by `eval/network.py` on {datetime.date.today()} at commit "
      f"`{info['here']['commit']}`. Two `nebula run` daemons, one on each machine, "
      "Noise-encrypted over TCP. Times are measured on the receiving machine's clock; each "
      f"size was run {a.runs} time(s) and the median is shown.")
    p("")
    p("## Setup")
    p("")
    p(f"| | {name['here']} | {name['there']} |")
    p("|---|---|---|")
    p(f"| OS | {info['here']['os']} | {info['there']['os']} |")
    p(f"| CPU | {info['here']['cpu']} | {info['there']['cpu']} |")
    p(f"| RAM | {info['here']['ram_gib']} GiB | {info['there']['ram_gib']} GiB |")

    def link_s(l):
        return f"{l['kind']} ({l['iface']}" + (f", {l['rate']})" if l["rate"] else ")")

    p(f"| Network | {link_s(link['here'])} | {link_s(link['there'])} |")
    p("")
    if rtt:
        p(f"Round-trip time (10 pings): {rtt['min_ms']:.1f} / {rtt['avg_ms']:.1f} / "
          f"{rtt['max_ms']:.1f} ms (min / average / max), {rtt['loss_pct']:g} % loss.")
        p("")
    for d in res["directions"].values():
        raw = d["raw_mib_s"]
        p(f"## {d['title']}")
        p("")
        p(f"Raw TCP with no Nebula involved (baseline, {a.raw_mib} MiB, median of {a.runs}): "
          f"**{raw:.1f} MiB/s**.")
        p("")
        p("### Large files")
        p("")
        p("Time runs from starting the receiving device until its copy is complete and "
          "verified, so it includes connecting, the handshake and the index exchange.")
        p("")
        p("| File size | Time | Throughput (min–max) | Share of raw TCP | Peak memory, sender | "
          "Peak memory, receiver | Copies identical (SHA-256) |")
        p("|---|---|---|---|---|---|---|")
        for s in d["sizes"]:
            p(f"| {fmt_size(s['mib'])} | {s['seconds']:.2f} s | {s['mib_per_s']:.1f} MiB/s "
              f"({s['mib_per_s_min']:.1f}–{s['mib_per_s_max']:.1f}) | "
              f"{100 * s['mib_per_s'] / raw:.0f} % | {s['peak_sender_mib']:.1f} MiB | "
              f"{s['peak_receiver_mib']:.1f} MiB | "
              f"{'yes' if s['identical'] else 'NO'} ({s['runs']} of {s['runs']}) |"
              if s["identical"] else
              f"| {fmt_size(s['mib'])} | {s['seconds']:.2f} s | {s['mib_per_s']:.1f} MiB/s | "
              f"{100 * s['mib_per_s'] / raw:.0f} % | {s['peak_sender_mib']:.1f} MiB | "
              f"{s['peak_receiver_mib']:.1f} MiB | NO |")
        p("")
        p(f"### Delta sync ({a.delta_mib} MiB file)")
        p("")
        p("\"File data fetched\" is chunk data the receiver asked for (from its log). \"On the "
          "wire\" is everything its network interface received meanwhile: Nebula's messages, "
          "encryption, TCP/IP headers, and any unrelated traffic on that network. \"Arrived "
          "after\" includes the sender noticing the change (its file watcher waits briefly for "
          "writes to settle).")
        p("")
        p("| Change | File data fetched | On the wire | Arrived after |")
        p("|---|---|---|---|")
        for x in d["delta"]:
            p(f"| {x['change']} | {fmt_bytes(x['transferred'])} | {fmt_bytes(x['wire_rx'])} | "
              f"{x['elapsed']:.2f} s |")
        p("")
        sm = d["small_s"]
        p(f"New 1 KiB file, created on the sender until complete on the receiver ({len(sm)} "
          f"files): median {median(sm):.2f} s, fastest {min(sm):.2f} s, slowest {max(sm):.2f} s.")
        p("")
        rs = d.get("resume")
        if rs and rs.get("skipped"):
            p(f"### Resume\n\nSkipped: the {fmt_size(rs['mib'])} file finished before it could "
              "be interrupted.\n")
        elif rs:
            total = rs["mib"] * MIB
            chunks = rs.get("resumed_chunks")
            p("### Resume after the receiver is killed (kill -9) mid-transfer")
            p("")
            p(f"- File: {fmt_size(rs['mib'])}. Killed with {fmt_bytes(rs['kept_bytes'])} "
              f"({100 * rs['kept_bytes'] / total:.0f} %) on disk.")
            p(f"- After restarting, the copy was complete in {rs['elapsed']:.2f} s, fetching "
              f"{fmt_bytes(rs['transferred'])} ({100 * rs['transferred'] / total:.0f} % of the "
              f"file); copy identical: {'yes' if rs['identical'] else 'NO'}.")
            if chunks:
                p(f"- Receiver log: {chunks[0]} of {chunks[1]} chunks were already on disk.")
            p("")
    p(f"Raw data: `network-{label}.csv` (every run) and `network-{label}.json`.")
    return "\n".join(L) + "\n"


# ------------------------------------------------------------------- main


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    r = sub.add_parser("run", help="run the evaluation against another machine")
    r.add_argument("host", help="the other machine for ssh (user@host), or `local` for a self-test")
    r.add_argument("--remote-dir", default="~/nebula", help="this repo on the other machine")
    r.add_argument("--label", help="names the result files (default: date and time)")
    r.add_argument("--sizes", type=int, nargs="+", default=[1, 100, 1024], metavar="MIB")
    r.add_argument("--runs", type=int, default=3, help="runs per size (median reported)")
    r.add_argument("--directions", nargs="+", choices=["push", "pull"], default=["push", "pull"],
                   help="push: this machine sends; pull: the other machine sends")
    r.add_argument("--raw-mib", type=int, default=100)
    r.add_argument("--delta-mib", type=int, default=100)
    r.add_argument("--small", type=int, default=5, help="number of small files")
    r.add_argument("--no-resume", action="store_true")
    r.add_argument("--no-build", action="store_true")
    r.add_argument("--quick", action="store_true", help="1 and 100 MiB, 1 run each")
    r.set_defaults(func=cmd_run)

    n = sub.add_parser("node", help="(internal) one step on this machine")
    ns = n.add_subparsers(dest="step", required=True)
    ns.add_parser("info").set_defaults(func=node_info)
    x = ns.add_parser("link")
    x.add_argument("peer_ip")
    x.set_defaults(func=node_link)
    ns.add_parser("cleanup").set_defaults(func=node_cleanup)
    ns.add_parser("prep-sender").set_defaults(func=node_prep_sender)
    x = ns.add_parser("prep-receiver")
    x.add_argument("code")
    x.add_argument("sender_ip")
    x.set_defaults(func=node_prep_receiver)
    x = ns.add_parser("start-sender")
    x.add_argument("mib", type=int)
    x.add_argument("file")
    x.set_defaults(func=node_start_sender)
    x = ns.add_parser("sample")
    x.add_argument("pid", type=int)
    x.add_argument("out")
    x.set_defaults(func=node_sample)
    ns.add_parser("stop-sender").set_defaults(func=node_stop_sender)
    ns.add_parser("stop-receiver").set_defaults(func=node_stop_receiver)
    x = ns.add_parser("receive")
    x.add_argument("sender_ip")
    x.add_argument("file")
    x.add_argument("--keep", action="store_true")
    x.add_argument("--kill-at-half", action="store_true")
    x.add_argument("--size", type=int, default=0)
    x.set_defaults(func=node_receive)
    x = ns.add_parser("wait-update")
    x.add_argument("sender_ip")
    x.add_argument("file")
    x.set_defaults(func=node_wait_update)
    x = ns.add_parser("edit")
    x.add_argument("file")
    x.add_argument("kind")
    x.set_defaults(func=node_edit)
    x = ns.add_parser("tcp-serve")
    x.add_argument("mib", type=int)
    x.set_defaults(func=node_tcp_serve)
    x = ns.add_parser("_raw-server")
    x.add_argument("mib", type=int)
    x.set_defaults(func=node_raw_server)
    x = ns.add_parser("tcp-fetch")
    x.add_argument("sender_ip")
    x.set_defaults(func=node_tcp_fetch)

    a = ap.parse_args()
    if a.cmd == "run" and a.quick:
        a.sizes, a.runs = [1, 100], 1
    a.func(a)


if __name__ == "__main__":
    main()

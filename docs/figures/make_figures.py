#!/usr/bin/env python3
"""Draws the paper's appendix figures as SVG, then PNG (for Word) and PDF
(vector) with rsvg-convert:

    docs/figures/make_figures.py

Every label is taken from the code it describes; update both together.
"""

import subprocess
from html import escape
from pathlib import Path

OUT = Path(__file__).resolve().parent
FONT = "Helvetica, Arial, sans-serif"
INK = "#1a1a1a"
MUTED = "#555555"
LINE = "#333333"
FILL = "#f2f2f2"
FILL2 = "#e2e2e2"
BAND = "#f7f7f7"


def text(x, y, s, size=15, weight="normal", anchor="middle", color=INK, style="normal"):
    return (f'<text x="{x}" y="{y}" font-family="{FONT}" font-size="{size}" '
            f'font-weight="{weight}" font-style="{style}" text-anchor="{anchor}" '
            f'fill="{color}">{escape(s)}</text>')


def lines(x, y, rows, size=15, gap=None, **kw):
    gap = gap or size * 1.35
    return "".join(text(x, y + i * gap, r, size=size, **kw) for i, r in enumerate(rows))


def rect(x, y, w, h, fill=FILL, stroke=LINE, rx=6, width=1.5, dash=None):
    d = f' stroke-dasharray="{dash}"' if dash else ""
    return (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}" '
            f'stroke="{stroke}" stroke-width="{width}"{d}/>')


def arrow(x1, y1, x2, y2, dash=None, width=1.6, color=LINE, both=False):
    d = f' stroke-dasharray="{dash}"' if dash else ""
    start = ' marker-start="url(#head)"' if both else ""
    return (f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{color}" '
            f'stroke-width="{width}"{d} marker-end="url(#head)"{start}/>')


def svg(w, h, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
            f'viewBox="0 0 {w} {h}">'
            '<defs><marker id="head" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" '
            f'markerHeight="8" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" '
            f'fill="{LINE}"/></marker></defs>'
            f'<rect width="{w}" height="{h}" fill="white"/>{body}</svg>')


def save(name, content):
    path = OUT / f"{name}.svg"
    path.write_text(content)
    subprocess.run(["rsvg-convert", "-z", "3", "-o", str(OUT / f"{name}.png"), str(path)],
                   check=True)
    subprocess.run(["rsvg-convert", "-f", "pdf", "-o", str(OUT / f"{name}.pdf"), str(path)],
                   check=True)
    print(f"wrote {name}.svg, .png, .pdf")


# ------------------------------------------------------------ architecture


def architecture():
    W, H = 1440, 900
    b = []
    X0, BW = 320, 800  # the crate stack; outside things on either side
    GAP = 24

    def box(x, y, w, h, name, role, parts, cols, fill=FILL, part_h=64):
        b.append(rect(x, y, w, h, fill=fill))
        b.append(text(x + 18, y + 30, name, 19, "bold", "start"))
        if role:
            b.append(text(x + 18, y + 52, role, 14, anchor="start", color=MUTED))
        top = y + (66 if role else 46)
        pw = (w - 36 - 12 * (cols - 1)) / cols
        for i, p in enumerate(parts):
            px = x + 18 + (i % cols) * (pw + 12)
            py = top + (i // cols) * (part_h + 12)
            rows = p.split("\n")
            b.append(rect(px, py, pw, part_h, fill="white", rx=4, width=1))
            b.append(lines(px + pw / 2, py + part_h / 2 - (len(rows) - 1) * 9.5 + 5, rows,
                           size=14, gap=19))

    b.append(text(W / 2, 38, "Nebula on one device: crates and dependencies", 22, "bold"))

    # Front ends.
    fy, fh = 70, 112
    half = (BW - GAP) / 2
    for i, (name, role, part) in enumerate([
        ("nebula-cli", "terminal", "the nebula command\npair · add · run · ping"),
        ("nebula-app", "desktop window (Tauri)", "bundled HTML/CSS/JS page;\nno web server"),
    ]):
        x = X0 + i * (half + GAP)
        b.append(rect(x, fy, half, fh, fill=FILL2))
        b.append(text(x + half / 2, fy + 30, name, 19, "bold"))
        b.append(text(x + half / 2, fy + 52, role, 14, color=MUTED))
        b.append(lines(x + half / 2, fy + 78, part.split("\n"), 14, gap=19))

    ny, nh = 232, 144
    box(X0, ny, BW, nh, "nebula-node", "the running device, shared by both front ends",
        ["sync daemon\nsessions · dialling", "pairing flows", "status and\nlive event stream"], 3)

    ry, rh = 426, 230
    box(X0, ry, half, rh, "nebula-sync", "keeping folders in step",
        ["sync engine\n(state machine)", "scanner and\nfile watcher", "wire protocol\nmessages",
         "manifest store\nSQLite (WAL)"], 2)
    box(X0 + half + GAP, ry, half, rh, "nebula-net", "talking to other devices securely",
        ["Noise XX\nencrypted sessions", "SPAKE2 + Noise\nXXpsk2 pairing", "mDNS\ndiscovery",
         "4-word\nsecurity codes"], 2)

    cy, ch = 706, 132
    box(X0, cy, BW, ch, "nebula-core", "pure logic: no network or file access",
        ["content-defined\nchunker", "manifest\ntypes", "version\nvectors", "conflict\nrules"],
        4, fill=FILL2, part_h=50)

    # Dependencies: an arrow from a crate to each crate it uses.
    for i in range(2):
        x = X0 + i * (half + GAP) + half / 2
        b.append(arrow(x, fy + fh, x, ny))
        b.append(arrow(x, ny + nh, x, ry))
        b.append(arrow(x, ry + rh, x, cy))

    # Outside this device.
    def outside(x, y, rows, sub):
        w, h = 250, 150
        b.append(rect(x, y, w, h, fill="white", dash="6 4"))
        b.append(lines(x + w / 2, y + 48, rows, 15, gap=21))
        b.append(lines(x + w / 2, y + 108, sub, 13, color=MUTED, gap=18))

    oy = ry + rh / 2 - 75
    outside(30, oy, ["Synced folders", "on this device's disk"],
            ["watched for changes; written", "via temp file + atomic rename"])
    b.append(arrow(280, ry + rh / 2, X0, ry + rh / 2, both=True))
    outside(W - 280, oy, ["Paired devices", "on the local network"],
            ["encrypted TCP + mDNS;", "nothing goes to the internet"])
    b.append(arrow(X0 + BW, ry + rh / 2, W - 280, ry + rh / 2, both=True))

    b.append(text(W / 2, H - 22, "Arrows point from a crate to the crates it uses. The CLI also "
                  "calls the lower crates directly for one-off commands such as ping.", 13,
                  color=MUTED))
    save("architecture", svg(W, H, "".join(b)))


# ------------------------------------------------------- sequence diagrams


class Seq:
    def __init__(self, title, left, right, width=1200):
        self.W = width
        self.L, self.R = 300, width - 300
        self.y = 150
        self.b = [text(width / 2, 38, title, 22, "bold")]
        for x, (name, sub) in ((self.L, left), (self.R, right)):
            self.b.append(rect(x - 150, 62, 300, 60, fill=FILL2))
            self.b.append(text(x, 88, name, 18, "bold"))
            self.b.append(text(x, 109, sub, 13, color=MUTED))

    def msg(self, label, to_right=True, sub=None, dash=None, gap=48):
        self.y += gap if not sub else gap + 14
        x1, x2 = (self.L, self.R) if to_right else (self.R, self.L)
        top = self.y - 10 - (16 if sub else 0)
        self.b.append(text(self.W / 2, top, label, 15))
        if sub:
            self.b.append(text(self.W / 2, top + 17, sub, 13, color=MUTED))
        self.b.append(arrow(x1, self.y, x2, self.y, dash=dash))

    def note(self, side, rows, gap=18, h=None):
        x = {"L": self.L, "R": self.R, "both": self.W / 2}[side]
        w = 270 if side != "both" else self.R - self.L + 120
        h = h or 18 + 19 * len(rows)
        self.y += gap
        self.b.append(rect(x - w / 2, self.y, w, h, fill="white", rx=4, width=1))
        self.b.append(lines(x, self.y + 22, rows, 13.5, gap=19))
        self.y += h

    def notes_both(self, left_rows, right_rows, gap=18):
        h = 18 + 19 * max(len(left_rows), len(right_rows))
        self.y += gap
        for x, rows in ((self.L, left_rows), (self.R, right_rows)):
            self.b.append(rect(x - 135, self.y, 270, h, fill="white", rx=4, width=1))
            self.b.append(lines(x, self.y + 22, rows, 13.5, gap=19))
        self.y += h

    def phase(self, n, label):
        self.y += 34
        self.b.append(f'<line x1="40" y1="{self.y}" x2="{self.W - 40}" y2="{self.y}" '
                      f'stroke="#bbbbbb" stroke-width="1"/>')
        self.b.append(f'<rect x="40" y="{self.y}" width="{len(label) * 8.6 + 52}" height="26" '
                      f'fill="{BAND}" stroke="#bbbbbb" stroke-width="1"/>')
        self.b.append(text(52, self.y + 18, f"{n}  {label}", 14, "bold", "start"))
        self.y += 12

    def save(self, name, footer):
        H = self.y + 70
        life = "".join(
            f'<line x1="{x}" y1="122" x2="{x}" y2="{H - 50}" stroke="{MUTED}" '
            'stroke-width="1.2" stroke-dasharray="5 5"/>' for x in (self.L, self.R))
        foot = lines(40, H - 26, footer, 13, anchor="start", color=MUTED, gap=17)
        save(name, svg(self.W, H + 17 * (len(footer) - 1), life + "".join(self.b) + foot))


def sync_sequence():
    s = Seq("Synchronization between two paired devices",
            ("Device A", "has a new file"), ("Device B", "receives it"))
    s.phase(1, "Find and connect")
    s.msg("mDNS: _nebula._tcp (device ID and port only)", to_right=False, dash="6 4")
    s.msg("TCP connection")
    s.phase(2, "Noise XX handshake (Curve25519, ChaCha20-Poly1305, BLAKE2s; tokens in Noise notation)")
    s.msg("e")
    s.msg("e, ee, s, es", to_right=False)
    s.msg("s, se")
    s.notes_both(["B's static key must be in", "the allowlist, or A hangs up"],
                 ["A's static key must be in", "the allowlist, or B hangs up"])
    s.phase(3, "Exchange manifests (every message from here on is encrypted)")
    s.msg("Hello { name, protocol version }", sub="sent by both devices")
    s.msg("Index { folder, entries }", sub="whole manifest per shared folder, both ways")
    s.note("R", ["for each file, compare version", "vectors: newer → fetch; older →",
                 "keep; concurrent → conflict copy"])
    s.phase(4, "Fetch only the missing chunks")
    s.msg("Request { id, folder, chunk hash }", to_right=False,
          sub="up to 32 outstanding at a time")
    s.msg("Chunk { id, data }")
    s.note("R", ["check the chunk's BLAKE3 hash,", "write it into a temporary file"])
    s.msg("… repeated until every missing chunk has arrived …", to_right=False, dash="2 5",
          gap=40)
    s.note("R", ["whole-file hash matches → rename", "into place atomically; store the",
                 "merged version vector"])
    s.phase(5, "Later edits")
    s.note("L", ["file watcher (0.5 s debounce)", "→ rescan → new chunk list,",
                 "version vector bumped"])
    s.msg("Index { folder, changed entries only }")
    s.msg("Request / Chunk only for chunks B does not have", to_right=False)
    s.save("sync-sequence", [
        "If the connection drops, chunks already in the temporary file are kept and only the "
        "rest are requested after reconnecting.",
        "Messages: crates/nebula-sync/src/protocol.rs. Handshake: crates/nebula-net/src/"
        "transport.rs. Decisions: crates/nebula-core/src/conflict.rs."])


def pairing_sequence():
    s = Seq("Pairing two devices with a one-time code",
            ("Device A", "shows the code"), ("Device B", "user types the code"))
    s.phase(1, "Offer")
    s.note("L", ["random 6-digit code; valid", "120 s and for 3 wrong tries"])
    s.msg("mDNS: _nebula-pair._tcp", dash="6 4")
    s.note("both", ["the user reads the code from A's screen and enters it on B"], gap=22,
           h=34)
    s.msg("TCP connection", to_right=False)
    s.phase(2, "SPAKE2 (Ed25519) with the code as the password")
    s.msg("SPAKE2 message (B's share)", to_right=False)
    s.msg("SPAKE2 message (A's share)")
    s.notes_both(["32-byte key K"], ["32-byte key K"])
    s.note("both", ["K is the same on both sides only if both used the same code; an "
                    "eavesdropper cannot test guesses offline"], gap=10, h=34)
    s.phase(3, "Noise XXpsk2 handshake, PSK = K, with each device's long-term key")
    s.msg("e", to_right=False)
    s.msg("e, ee, s, es, psk  +  A's name (encrypted)",
          sub="B can decrypt this only if its K matches: a wrong code fails here")
    s.msg("s, se  +  B's name (encrypted)", to_right=False)
    s.msg("empty encrypted message: \"accepted\"")
    s.phase(4, "Remember and verify")
    s.notes_both(["store B's public key and", "name in the allowlist"],
                 ["store A's public key and", "name in the allowlist"])
    s.notes_both(["show 4 words derived from", "the handshake hash"],
                 ["show 4 words derived from", "the handshake hash"], gap=12)
    s.note("both", ["the users check the four words match; if not, someone was in the "
                    "middle, so unpair and try again"], gap=12, h=34)
    s.save("pairing-sequence", [
        "Only connections that reach SPAKE2 count as attempts; the code stops working after "
        "3 failures or 120 s.",
        "Code: crates/nebula-net/src/pairing.rs (protocol), crates/nebula-net/src/sas.rs "
        "(security words), ADR docs/decisions/0005."])


if __name__ == "__main__":
    architecture()
    sync_sequence()
    pairing_sequence()

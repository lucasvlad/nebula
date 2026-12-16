//! `.nebulaignore` rules (#8): gitignore-like, deliberately small.
//!
//! One pattern per line, in the `.nebulaignore` file at the folder root:
//!
//! - blank lines and lines starting with `#` are skipped;
//! - `*` matches any run of characters within one path component, `?` one
//!   character, and `**` any number of whole components (including none);
//! - a pattern **without** `/` matches the name of a file or directory at any
//!   depth (`*.log`, `node_modules`);
//! - a pattern **with** a `/` in the middle is anchored to the folder root
//!   (`docs/*.pdf` matches `docs/a.pdf` but not `x/docs/a.pdf`); a leading
//!   `/` also anchors (`/build`); `**/x` matches `x` at any depth;
//! - a trailing `/` matches directories only (`build/`);
//! - an ignored directory ignores everything below it;
//! - `!` negation is **not** supported in v0.1; treat such a line as a literal.
//!
//! Built-in defaults always apply: `.DS_Store`, `Thumbs.db`, `desktop.ini`,
//! `~$*` (Office lock files) and Nebula's own `.nebula-tmp-*` files.
//! The `.nebulaignore` file itself is synced like any other file.
//!
//! SCAFFOLD (#8): replace every `unimplemented!` and remove the
//! `#[ignore = "scaffold #8"]` lines in the tests below.

use std::io;
use std::path::Path;

use nebula_core::path::RelPath;

/// Name of the per-folder ignore file.
pub const IGNORE_FILE: &str = ".nebulaignore";

/// Patterns that are ignored in every folder.
pub const DEFAULT_PATTERNS: &[&str] = &[
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    "~$*",
    ".nebula-tmp-*",
];

#[derive(Debug, Clone, Default)]
pub struct IgnoreRules {
    // Your representation; change freely (e.g. pre-split pattern components).
    #[allow(dead_code)] // used once #8 is implemented
    patterns: Vec<String>,
}

impl IgnoreRules {
    /// Only the built-in defaults.
    pub fn defaults() -> Self {
        unimplemented!("#8: IgnoreRules::defaults")
    }

    /// Defaults plus the rules in `text` (the contents of a `.nebulaignore`).
    pub fn parse(text: &str) -> Self {
        let _ = text;
        unimplemented!("#8: IgnoreRules::parse")
    }

    /// Read `root/.nebulaignore` if it exists; defaults only if it doesn't.
    pub fn load(root: &Path) -> io::Result<Self> {
        let _ = root;
        unimplemented!("#8: IgnoreRules::load")
    }

    /// Whether `path` (a file, or a directory if `is_dir`) is ignored, either
    /// directly or because one of its parent directories is.
    pub fn is_ignored(&self, path: &RelPath, is_dir: bool) -> bool {
        let _ = (path, is_dir);
        unimplemented!("#8: IgnoreRules::is_ignored")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ignored(rules: &IgnoreRules, path: &str) -> bool {
        rules.is_ignored(&RelPath::new(path).unwrap(), false)
    }

    fn ignored_dir(rules: &IgnoreRules, path: &str) -> bool {
        rules.is_ignored(&RelPath::new(path).unwrap(), true)
    }

    #[test]
    #[ignore = "scaffold #8"]
    fn defaults_apply_at_any_depth() {
        let rules = IgnoreRules::defaults();
        assert!(ignored(&rules, ".DS_Store"));
        assert!(ignored(&rules, "photos/2026/.DS_Store"));
        assert!(ignored(&rules, "Thumbs.db"));
        assert!(ignored(&rules, "work/~$report.docx"));
        assert!(ignored(&rules, "a/.nebula-tmp-1234"));
        assert!(!ignored(&rules, "report.docx"));
        assert!(
            !ignored(&rules, IGNORE_FILE),
            "the ignore file itself syncs"
        );
    }

    #[test]
    #[ignore = "scaffold #8"]
    fn comments_and_blank_lines_are_skipped() {
        let rules = IgnoreRules::parse("# a comment\n\n   \n*.log\n");
        assert!(ignored(&rules, "x.log"));
        assert!(!ignored(&rules, "# a comment"));
        assert!(ignored(&rules, ".DS_Store"), "defaults still apply");
    }

    #[test]
    #[ignore = "scaffold #8"]
    fn unanchored_patterns_match_names_anywhere() {
        let rules = IgnoreRules::parse("*.tmp\nnode_modules\nfile?.txt\n");
        assert!(ignored(&rules, "a.tmp"));
        assert!(ignored(&rules, "deep/er/b.tmp"));
        assert!(
            ignored(&rules, "web/node_modules/react/index.js"),
            "children of an ignored dir"
        );
        assert!(ignored(&rules, "file1.txt"));
        assert!(!ignored(&rules, "file10.txt"));
        assert!(!ignored(&rules, "a.tmp.keep"));
    }

    #[test]
    #[ignore = "scaffold #8"]
    fn trailing_slash_matches_directories_only() {
        let rules = IgnoreRules::parse("build/\n");
        assert!(ignored_dir(&rules, "build"));
        assert!(ignored(&rules, "build/out.bin"));
        assert!(ignored_dir(&rules, "sub/build"));
        assert!(!ignored(&rules, "build"), "a *file* named build is kept");
    }

    #[test]
    #[ignore = "scaffold #8"]
    fn patterns_with_a_slash_are_anchored_to_the_root() {
        let rules = IgnoreRules::parse("docs/*.pdf\n/private\n");
        assert!(ignored(&rules, "docs/a.pdf"));
        assert!(!ignored(&rules, "x/docs/a.pdf"));
        assert!(
            !ignored(&rules, "docs/sub/a.pdf"),
            "* stays within one component"
        );
        assert!(ignored(&rules, "private"));
        assert!(ignored(&rules, "private/diary.txt"));
        assert!(!ignored(&rules, "notes/private"));
    }

    #[test]
    #[ignore = "scaffold #8"]
    fn double_star_matches_any_number_of_components() {
        let rules = IgnoreRules::parse("**/cache\nlogs/**/*.log\n");
        assert!(ignored_dir(&rules, "cache"));
        assert!(ignored(&rules, "a/b/cache/x"));
        assert!(ignored(&rules, "logs/a.log"));
        assert!(ignored(&rules, "logs/2026/12/a.log"));
        assert!(!ignored(&rules, "other/logs/a.log"));
    }

    #[test]
    #[ignore = "scaffold #8"]
    fn load_reads_the_file_or_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let rules = IgnoreRules::load(dir.path()).unwrap();
        assert!(ignored(&rules, ".DS_Store"));
        assert!(!ignored(&rules, "a.log"));

        std::fs::write(dir.path().join(IGNORE_FILE), "*.log\n").unwrap();
        let rules = IgnoreRules::load(dir.path()).unwrap();
        assert!(ignored(&rules, "a.log"));
    }
}

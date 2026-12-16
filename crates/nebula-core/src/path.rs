//! `RelPath`: the only representation of a path inside a synced folder (#4).
//!
//! Every path Nebula stores, compares or (later) sends over the wire is a
//! `RelPath`, so the rules below are enforced once, here:
//!
//! - UTF-8, NFC-normalised (macOS may hand back NFD names);
//! - `/`-separated, relative, no empty, `.` or `..` components;
//! - each component valid on every OS: no Windows-reserved names (`CON`,
//!   `nul.txt`, `COM1`…), no `< > : " | ? * \` or control characters, no
//!   trailing dot or space;
//! - at most `MAX_PATH_BYTES` in total and `MAX_COMPONENT_BYTES` per component.
//!
//! SCAFFOLD (#4): replace every `unimplemented!` and remove the
//! `#[ignore = "scaffold #4"]` lines in the tests below.
//! Reference: capstone `crates/nebula-core/src/path.rs`.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
#[allow(unused_imports)] // you'll want `.nfc()` from this trait
use unicode_normalization::UnicodeNormalization;

pub const MAX_PATH_BYTES: usize = 4096;
pub const MAX_COMPONENT_BYTES: usize = 255;

/// A validated, normalised path relative to a folder root, e.g. `docs/a.txt`.
/// Deserializing goes through [`RelPath::new`], so an invalid path from a
/// peer is rejected at the boundary.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RelPath(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    #[error("path is empty")]
    Empty,
    #[error("path is absolute")]
    Absolute,
    /// An empty, `.` or `..` component, or one with a trailing dot or space.
    #[error("invalid path component {0:?}")]
    BadComponent(String),
    #[error("character {0:?} is not allowed in file names")]
    BadChar(char),
    #[error("{0:?} is a reserved name on Windows")]
    Reserved(String),
    #[error("path or file name is too long")]
    TooLong,
}

impl RelPath {
    /// Validate and normalise `s`. Accepts `\` as a separator too (Windows
    /// input) and normalises it to `/`.
    pub fn new(s: &str) -> Result<Self, PathError> {
        let _ = s;
        unimplemented!("#4: RelPath::new")
    }

    /// Build from separate components, e.g. from `Path::components()`.
    pub fn from_components<'a>(
        components: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, PathError> {
        let _ = components;
        unimplemented!("#4: RelPath::from_components")
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Last component: `"b.txt"` for `a/b.txt`.
    pub fn file_name(&self) -> &str {
        unimplemented!("#4: RelPath::file_name")
    }

    /// Everything before the last component, or `None` at the top level.
    pub fn parent(&self) -> Option<&str> {
        unimplemented!("#4: RelPath::parent")
    }

    pub fn components(&self) -> std::str::Split<'_, char> {
        unimplemented!("#4: RelPath::components")
    }

    /// Key under which paths that differ only in letter case compare equal
    /// (Unicode-aware lowercase of the whole path).
    pub fn case_key(&self) -> String {
        unimplemented!("#4: RelPath::case_key")
    }
}

/// Paths that would collide on a case-insensitive filesystem (macOS,
/// Windows), checking every directory prefix too: `A/x` and `a/y` collide
/// because `A` and `a` are the same directory there. Returns every member of
/// each colliding group.
pub fn case_collisions<'a>(paths: impl IntoIterator<Item = &'a RelPath>) -> BTreeSet<&'a RelPath> {
    let _ = paths;
    unimplemented!("#4: case_collisions")
}

impl TryFrom<String> for RelPath {
    type Error = PathError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::new(&s)
    }
}

impl From<RelPath> for String {
    fn from(path: RelPath) -> Self {
        path.0
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn p(s: &str) -> RelPath {
        RelPath::new(s).unwrap()
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn accepts_ordinary_paths() {
        assert_eq!(p("a.txt").as_str(), "a.txt");
        assert_eq!(p("docs/notes/a.txt").as_str(), "docs/notes/a.txt");
        assert_eq!(p(".hidden/file").as_str(), ".hidden/file");
        assert_eq!(p("ünïcödé/日本語.md").as_str(), "ünïcödé/日本語.md");
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn normalises_backslashes() {
        assert_eq!(p(r"docs\a.txt").as_str(), "docs/a.txt");
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn normalises_nfd_to_nfc() {
        let nfd = "cafe\u{301}.txt"; // e + combining acute accent
        let nfc = "caf\u{e9}.txt";
        assert_eq!(p(nfd), p(nfc));
        assert_eq!(p(nfd).as_str(), nfc);
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn rejects_empty_and_absolute() {
        assert_eq!(RelPath::new(""), Err(PathError::Empty));
        assert_eq!(RelPath::new("/etc/passwd"), Err(PathError::Absolute));
        assert_eq!(RelPath::new(r"\\server\share"), Err(PathError::Absolute));
        assert_eq!(RelPath::new("C:/Windows"), Err(PathError::Absolute));
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn rejects_dot_components_and_empty_components() {
        for bad in ["..", "a/../b", "./a", "a/./b", "a//b", "a/", "../escape"] {
            assert!(
                matches!(RelPath::new(bad), Err(PathError::BadComponent(_))),
                "{bad:?} should be rejected"
            );
        }
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn rejects_trailing_dot_or_space() {
        assert!(matches!(
            RelPath::new("a./b"),
            Err(PathError::BadComponent(_))
        ));
        assert!(matches!(
            RelPath::new("a/b "),
            Err(PathError::BadComponent(_))
        ));
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn rejects_characters_invalid_on_windows_or_control_chars() {
        for c in ['<', '>', ':', '"', '|', '?', '*', '\0', '\n', '\u{1f}'] {
            let s = format!("ab{c}c"); // not "a:b", which looks like a drive letter
            assert_eq!(RelPath::new(&s), Err(PathError::BadChar(c)), "{s:?}");
        }
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn rejects_windows_reserved_names_in_any_case_and_with_extensions() {
        for name in [
            "CON",
            "con",
            "Nul.txt",
            "aux.tar.gz",
            "COM1",
            "lpt9.log",
            "dir/PRN",
        ] {
            assert!(
                matches!(RelPath::new(name), Err(PathError::Reserved(_))),
                "{name:?} should be reserved"
            );
        }
        // Only the exact names are reserved.
        assert!(RelPath::new("console.txt").is_ok());
        assert!(RelPath::new("COM10").is_ok());
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn enforces_length_limits() {
        let long_name = "x".repeat(MAX_COMPONENT_BYTES + 1);
        assert_eq!(RelPath::new(&long_name), Err(PathError::TooLong));
        let ok_name = "x".repeat(MAX_COMPONENT_BYTES);
        assert!(RelPath::new(&ok_name).is_ok());

        let deep = vec!["d".repeat(200); MAX_PATH_BYTES / 200 + 1].join("/");
        assert_eq!(RelPath::new(&deep), Err(PathError::TooLong));
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn accessors() {
        let path = p("a/b/c.txt");
        assert_eq!(path.file_name(), "c.txt");
        assert_eq!(path.parent(), Some("a/b"));
        assert_eq!(path.components().collect::<Vec<_>>(), ["a", "b", "c.txt"]);
        assert_eq!(p("top.txt").parent(), None);
        assert_eq!(p("Docs/ReadMe.MD").case_key(), "docs/readme.md");
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn from_components_validates_like_new() {
        assert_eq!(RelPath::from_components(["a", "b.txt"]), Ok(p("a/b.txt")));
        assert!(RelPath::from_components(["a", ".."]).is_err());
        assert!(
            RelPath::from_components(["a/b"]).is_err(),
            "a component can't contain /"
        );
        assert_eq!(RelPath::from_components([]), Err(PathError::Empty));
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn case_collisions_checks_files_and_directory_prefixes() {
        let paths = [
            p("Readme.md"),
            p("README.md"),
            p("Docs/a"),
            p("docs/b"),
            p("unique"),
        ];
        let hits: Vec<&str> = case_collisions(&paths)
            .into_iter()
            .map(RelPath::as_str)
            .collect();
        assert_eq!(hits, ["Docs/a", "README.md", "Readme.md", "docs/b"]);
        assert!(case_collisions(&[p("a"), p("b")]).is_empty());
    }

    #[test]
    #[ignore = "scaffold #4"]
    fn serde_rejects_invalid_paths() {
        let good = postcard::to_stdvec(&"a/b.txt".to_owned()).unwrap();
        assert_eq!(
            postcard::from_bytes::<RelPath>(&good).unwrap(),
            p("a/b.txt")
        );
        let bad = postcard::to_stdvec(&"../etc/passwd".to_owned()).unwrap();
        assert!(postcard::from_bytes::<RelPath>(&bad).is_err());
    }

    proptest! {
        #[test]
        #[ignore = "scaffold #4"]
        fn valid_paths_round_trip_through_serde(s in "[a-z0-9_-]{1,12}(/[a-z0-9_. -]{0,10}[a-z0-9]){0,4}") {
            let path = RelPath::new(&s).unwrap();
            let bytes = postcard::to_stdvec(&path).unwrap();
            prop_assert_eq!(postcard::from_bytes::<RelPath>(&bytes).unwrap(), path);
        }

        #[test]
        #[ignore = "scaffold #4"]
        fn new_never_panics_and_is_idempotent(s in "\\PC{0,64}") {
            if let Ok(path) = RelPath::new(&s) {
                prop_assert_eq!(RelPath::new(path.as_str()).unwrap(), path);
            }
        }
    }
}

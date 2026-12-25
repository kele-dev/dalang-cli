//! `mandor.json`: a folder's own suggestions for tasks that write, kept in the repository
//! so everyone on a team starts from the same settings.
//!
//! ```json
//! { "setup": "npm ci", "check": "npm test", "mode": "approve" }
//! ```
//!
//! Every field is optional and unknown fields are ignored. The file is only read: the
//! app shows what it suggests and uses it after the user agrees, because a command in a
//! repository is someone else's command until the user says otherwise.

use serde::Deserialize;

use crate::spec::{validate_accept, validate_setup};
use crate::tr;

/// The file name, at the root of the folder the user opened.
pub const FILE_NAME: &str = "mandor.json";

/// Largest file read, in bytes.
pub const MAX_BYTES: u64 = 16 * 1024;

/// The write modes a file may suggest, as the app names them.
pub const MODES: [&str; 3] = ["read_only", "approve", "auto"];

/// What a `mandor.json` suggests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectFile {
    /// Run in the fresh worktree before the worker starts (for example `npm ci`).
    pub setup: Option<String>,
    /// The check run after the worker stops (the accept command).
    pub check: Option<String>,
    /// One of [`MODES`].
    pub mode: Option<String>,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    setup: Option<String>,
    #[serde(default)]
    check: Option<String>,
    #[serde(default)]
    mode: Option<String>,
}

impl ProjectFile {
    /// Reads the file's text. The message of an error is shown to the user as is.
    pub fn parse(text: &str) -> Result<Self, String> {
        let raw: Raw = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| tr!("not valid JSON ({e})", "bukan JSON yang valid ({e})"))?;
        let clean = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let file = Self {
            setup: clean(raw.setup),
            check: clean(raw.check),
            mode: clean(raw.mode),
        };
        if let Some(s) = &file.setup {
            validate_setup(s).map_err(|_| {
                tr!(
                    "setup must be one line of at most 4096 bytes",
                    "setup harus satu baris, paling panjang 4096 byte"
                )
            })?;
        }
        if let Some(c) = &file.check {
            validate_accept(c).map_err(|_| {
                tr!(
                    "check must be one line of at most 4096 bytes",
                    "check harus satu baris, paling panjang 4096 byte"
                )
            })?;
        }
        if let Some(m) = &file.mode
            && !MODES.contains(&m.as_str())
        {
            return Err(tr!(
                "unknown mode {m:?}; use read_only, approve or auto",
                "mode {m:?} tidak dikenal; pakai read_only, approve atau auto"
            ));
        }
        Ok(file)
    }

    /// True when the file suggests nothing.
    pub fn is_empty(&self) -> bool {
        self.setup.is_none() && self.check.is_none() && self.mode.is_none()
    }

    /// The suggestions as one string, so the app can tell whether the user already
    /// answered this version of the file.
    pub fn fingerprint(&self) -> String {
        let f = |s: &Option<String>| s.clone().unwrap_or_default();
        format!(
            "{}\u{1f}{}\u{1f}{}",
            f(&self.setup),
            f(&self.check),
            f(&self.mode)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_three_fields_and_ignores_the_rest() {
        let f = ProjectFile::parse(
            "\u{feff}{\"setup\":\" npm ci \",\"check\":\"npm test\",\"mode\":\"approve\",\"dev\":\"npm run dev\"}",
        )
        .expect("parse");
        assert_eq!(f.setup.as_deref(), Some("npm ci"));
        assert_eq!(f.check.as_deref(), Some("npm test"));
        assert_eq!(f.mode.as_deref(), Some("approve"));
        assert!(ProjectFile::parse("{}").expect("empty").is_empty());
        assert!(
            ProjectFile::parse("{\"setup\":\"  \"}")
                .expect("blank")
                .is_empty()
        );
    }

    #[test]
    fn refuses_what_mandor_would_not_run() {
        assert!(ProjectFile::parse("[1]").is_err());
        assert!(ProjectFile::parse("{\"setup\":\"a\\nb\"}").is_err());
        assert!(ProjectFile::parse("{\"check\":3}").is_err());
        assert!(ProjectFile::parse("{\"mode\":\"yolo\"}").is_err());
    }

    #[test]
    fn the_fingerprint_follows_the_suggestions_not_the_spacing() {
        let a = ProjectFile::parse("{\"setup\":\"npm ci\"}").expect("a");
        let b = ProjectFile::parse("{ \"setup\" : \"npm ci\" , \"x\": 1 }").expect("b");
        let c = ProjectFile::parse("{\"check\":\"npm ci\"}").expect("c");
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_ne!(a.fingerprint(), c.fingerprint());
    }
}

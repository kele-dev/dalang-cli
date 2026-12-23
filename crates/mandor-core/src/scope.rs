//! Path scopes for tasks that write: which files a task may change.
//!
//! A scope is a list of patterns, relative to the task's working directory, with `/` as
//! the separator on every OS:
//!
//! - `*` matches within one path segment, `**` matches any number of segments, `?`
//!   matches one character (not `/`).
//! - A pattern without `*` or `?` names a file or a folder: `src/auth` matches
//!   `src/auth` itself and everything under it.
//!
//! An empty scope means the whole working directory. Matching is case-sensitive, like
//! git paths.

use crate::error::{ErrorKind, MandorError};

/// Most patterns in one scope.
pub const MAX_PATTERNS: usize = 32;

/// Longest pattern, in bytes.
pub const MAX_PATTERN_BYTES: usize = 512;

/// Cleans one pattern: `\` becomes `/`, a leading `./` and trailing `/` are dropped.
/// Absolute paths, `..` segments and empty patterns are refused, because a scope can
/// only narrow the working directory.
pub fn normalize(pattern: &str) -> Result<String, MandorError> {
    let raw = pattern.trim();
    let bad =
        |why: &str| MandorError::new(ErrorKind::Usage, format!("scope pattern {raw:?} {why}"));
    if raw.is_empty() {
        return Err(bad("is empty"));
    }
    if raw.len() > MAX_PATTERN_BYTES {
        return Err(bad("is too long"));
    }
    if raw.contains(['[', ']', '{', '}', '\0']) {
        return Err(bad(
            "uses [ ] { }, which scopes do not support; use * and ** instead",
        ));
    }
    let mut p = raw.replace('\\', "/");
    if p.starts_with('/') || has_drive(&p) {
        return Err(bad(
            "is absolute; write it relative to the working directory",
        ));
    }
    while let Some(rest) = p.strip_prefix("./") {
        p = rest.to_string();
    }
    while p.ends_with('/') {
        p.pop();
    }
    let segments: Vec<&str> = p
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    if segments.contains(&"..") {
        return Err(bad("goes outside the working directory (..)"));
    }
    if segments.is_empty() {
        return Err(bad("names no path"));
    }
    Ok(segments.join("/"))
}

/// Cleans every pattern of a scope; see [`normalize`].
pub fn normalize_all(patterns: &[String]) -> Result<Vec<String>, MandorError> {
    if patterns.len() > MAX_PATTERNS {
        return Err(MandorError::new(
            ErrorKind::Usage,
            format!("a scope has at most {MAX_PATTERNS} patterns"),
        ));
    }
    let mut out: Vec<String> = Vec::with_capacity(patterns.len());
    for p in patterns {
        let n = normalize(p)?;
        if !out.contains(&n) {
            out.push(n);
        }
    }
    Ok(out)
}

fn has_drive(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn has_wildcard(p: &str) -> bool {
    p.contains(['*', '?'])
}

/// True when `path` (relative, `/`-separated) is inside the scope. An empty scope
/// allows every path.
pub fn allows(scope: &[String], path: &str) -> bool {
    scope.is_empty() || scope.iter().any(|p| matches(p, path))
}

/// True when one normalized pattern matches `path`.
pub fn matches(pattern: &str, path: &str) -> bool {
    let path = path.trim_start_matches("./");
    if !has_wildcard(pattern) {
        return path == pattern
            || path
                .strip_prefix(pattern)
                .is_some_and(|rest| rest.starts_with('/'));
    }
    let pat: Vec<&str> = pattern.split('/').collect();
    let segs: Vec<&str> = path.split('/').collect();
    match_segments(&pat, &segs)
}

fn match_segments(pat: &[&str], segs: &[&str]) -> bool {
    match pat.split_first() {
        None => segs.is_empty(),
        Some((&"**", rest)) => (0..=segs.len()).any(|i| match_segments(rest, &segs[i..])),
        Some((p, rest)) => match segs.split_first() {
            Some((s, srest)) => {
                match_one(p.as_bytes(), s.as_bytes()) && match_segments(rest, srest)
            }
            None => false,
        },
    }
}

/// Matches one segment with `*` and `?`.
fn match_one(p: &[u8], s: &[u8]) -> bool {
    let (mut pi, mut si) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while si < s.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = Some(pi);
            mark = si;
            pi += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

/// The folder a pattern cannot leave: its segments before the first wildcard.
fn fixed_prefix(pattern: &str) -> Vec<&str> {
    let segs: Vec<&str> = pattern.split('/').collect();
    if !has_wildcard(pattern) {
        return segs;
    }
    segs.into_iter().take_while(|s| !has_wildcard(s)).collect()
}

/// True when two scopes may touch the same file. It errs on the side of "yes": two
/// patterns overlap unless their fixed folders are clearly apart, and an empty scope
/// (the whole working directory) overlaps everything.
pub fn overlap(a: &[String], b: &[String]) -> bool {
    if a.is_empty() || b.is_empty() {
        return true;
    }
    a.iter().any(|pa| {
        b.iter().any(|pb| {
            let (fa, fb) = (fixed_prefix(pa), fixed_prefix(pb));
            let n = fa.len().min(fb.len());
            fa[..n] == fb[..n]
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_patterns() {
        assert_eq!(normalize("./src/auth/").unwrap(), "src/auth");
        assert_eq!(normalize(r"src\auth\*.rs").unwrap(), "src/auth/*.rs");
        assert_eq!(normalize("a//b/./c").unwrap(), "a/b/c");
        for bad in [
            "",
            "  ",
            "/etc",
            "C:/x",
            r"C:\x",
            "../x",
            "a/../../b",
            ".",
            "a[b]",
            "{a,b}",
        ] {
            assert!(normalize(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn plain_paths_match_the_folder_and_below() {
        assert!(matches("src/auth", "src/auth"));
        assert!(matches("src/auth", "src/auth/login.rs"));
        assert!(matches("src/auth", "src/auth/deep/x.rs"));
        assert!(!matches("src/auth", "src/authz.rs"));
        assert!(!matches("src/auth", "src"));
    }

    #[test]
    fn wildcards() {
        assert!(matches("src/*.rs", "src/main.rs"));
        assert!(!matches("src/*.rs", "src/a/main.rs"));
        assert!(matches("src/**/*.rs", "src/main.rs"));
        assert!(matches("src/**/*.rs", "src/a/b/main.rs"));
        assert!(matches("**/test_*.py", "tests/unit/test_auth.py"));
        assert!(matches("**", "anything/at/all"));
        assert!(matches("docs/?.md", "docs/a.md"));
        assert!(!matches("docs/?.md", "docs/ab.md"));
        assert!(matches("*.md", "README.md"));
        assert!(!matches("*.md", "docs/README.md"));
    }

    #[test]
    fn empty_scope_allows_everything() {
        assert!(allows(&[], "any/file"));
        let s = vec!["src".to_string(), "tests/**/*.rs".to_string()];
        assert!(allows(&s, "src/lib.rs"));
        assert!(allows(&s, "tests/a/b.rs"));
        assert!(!allows(&s, "Cargo.toml"));
    }

    #[test]
    fn overlap_is_conservative() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(overlap(&[], &v(&["src"])));
        assert!(overlap(&v(&["src"]), &v(&["src/auth"])));
        assert!(overlap(&v(&["src/**/*.rs"]), &v(&["src/auth/x.rs"])));
        assert!(overlap(&v(&["*.md"]), &v(&["docs"])));
        assert!(!overlap(&v(&["src/auth"]), &v(&["src/billing"])));
        assert!(!overlap(&v(&["docs/**"]), &v(&["src/**"])));
        assert!(!overlap(&v(&["src/auth"]), &v(&["src/authz"])));
    }

    #[test]
    fn caps_the_number_of_patterns() {
        let many: Vec<String> = (0..=MAX_PATTERNS).map(|i| format!("p{i}")).collect();
        assert!(normalize_all(&many).is_err());
        assert_eq!(
            normalize_all(&["a".into(), "./a".into()]).unwrap(),
            vec!["a".to_string()]
        );
    }
}

//! The files of a project folder, for `@` completion in the message box.

use std::collections::HashSet;
use std::path::Path;

use mandor_core::scope;

use crate::Runner;
use crate::worktree::Git;

/// Punctuation the window takes off the end of an `@word`, so a path that ends with one
/// cannot reach a scope as it is.
const CUT_BY_THE_WINDOW: [char; 10] = [',', ';', ':', '!', '?', ')', ']', '"', '\'', '.'];

impl Runner {
    /// Files and folders under `cwd` that git does not ignore and that match `query`,
    /// relative to `cwd`, with `/`; a folder ends with `/`. At most `limit`. Empty when
    /// `cwd` is not in a repository or git fails.
    pub async fn project_files(&self, cwd: &Path, query: &str, limit: usize) -> Vec<String> {
        let Some(data_dir) = &self.data_dir else {
            return vec![];
        };
        // The worktree git: a repository's own config cannot make it run a program.
        let Ok(git) = Git::find(&self.host, cwd, data_dir) else {
            return vec![];
        };
        let args = [
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ];
        match git.run(cwd, &args).await {
            Ok(out) if out.ok => rank(&out.stdout, query, limit),
            _ => vec![],
        }
    }
}

/// Picks and orders the matches from the output of `git ls-files -z`: first the names
/// that start with the query, then the names that contain it, then the paths that do;
/// shorter first, then by name. Case does not matter.
fn rank(raw: &[u8], query: &str, limit: usize) -> Vec<String> {
    // A set, because git lists an unmerged file once per side.
    let mut paths = HashSet::new();
    for entry in raw.split(|b| *b == 0) {
        let Ok(path) = std::str::from_utf8(entry) else {
            continue;
        };
        paths.extend(path.match_indices('/').map(|(i, _)| &path[..=i]));
        if !path.is_empty() {
            paths.insert(path);
        }
    }
    let query = query.replace('\\', "/").to_lowercase();
    let mut found: Vec<(u8, usize, String, &str)> = paths
        .into_iter()
        .filter(|p| fits_a_scope(p))
        .filter_map(|path| {
            let lower = path.to_lowercase();
            let trimmed = lower.trim_end_matches('/');
            let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
            let class = if name.starts_with(&query) {
                0
            } else if name.contains(&query) {
                1
            } else if lower.contains(&query) {
                2
            } else {
                return None;
            };
            Some((class, path.chars().count(), lower, path))
        })
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .take(limit)
        .map(|(.., path)| path.to_string())
        .collect()
}

/// True when `@path` in a message can become a scope that names this path.
fn fits_a_scope(path: &str) -> bool {
    !path.contains(|c: char| c.is_whitespace() || c == '@')
        && !path.ends_with(CUT_BY_THE_WINDOW)
        && scope::normalize(path).is_ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use mandor_adapters::HostEnv;

    use super::*;
    use crate::DATA_DIR_VAR;

    fn listed(paths: &[&str], query: &str) -> Vec<String> {
        let raw: Vec<u8> = paths
            .iter()
            .flat_map(|p| p.bytes().chain(std::iter::once(0)))
            .collect();
        rank(&raw, query, 20)
    }

    #[test]
    fn names_come_before_paths_and_shorter_before_longer() {
        let files = [
            "docs/app/notes.md",
            "src/my_app.rs",
            "src/application.rs",
            "src/App.svelte",
            "README.md",
        ];
        assert_eq!(
            listed(&files, "aPP"),
            [
                "docs/app/",
                "src/App.svelte",
                "src/application.rs",
                "src/my_app.rs",
                "docs/app/notes.md",
            ]
        );
        assert_eq!(listed(&["b.rs", "a.rs"], "rs"), ["a.rs", "b.rs"]);
    }

    #[test]
    fn folders_are_listed_and_each_path_once() {
        assert_eq!(
            listed(&["src/a/b.rs", "src/a/b.rs", "src/a/b.rs", "nested/"], ""),
            ["src/", "src/a/", "nested/", "src/a/b.rs"]
        );
        assert_eq!(listed(&["src/a/b.rs"], r"src\a\b"), ["src/a/b.rs"]);
        assert_eq!(listed(&["src/a/b.rs"], "zzz"), Vec::<String>::new());
    }

    #[test]
    fn paths_a_scope_cannot_hold_are_left_out() {
        let files = [
            "my file.txt",
            "a\tb.txt",
            "icon@2x.png",
            "src/[id]/page.ts",
            "src/{x}.ts",
            "copy(1)",
            "ok/(auth)/page.ts",
        ];
        assert_eq!(
            listed(&files, ""),
            ["ok/", "src/", "ok/(auth)/", "ok/(auth)/page.ts"]
        );
        assert_eq!(rank(b"bad\xff.rs\0good.rs\0", "", 20), ["good.rs"]);
    }

    #[test]
    fn the_list_stops_at_the_limit() {
        assert_eq!(rank(b"a\0b\0c\0", "", 2), ["a", "b"]);
    }

    #[tokio::test]
    async fn git_lists_new_files_but_not_ignored_ones_relative_to_the_folder() {
        let data = tempfile::tempdir().expect("tempdir");
        let repo = tempfile::tempdir().expect("tempdir");
        let mut host = HostEnv::from_process();
        host.set(DATA_DIR_VAR, data.path().to_string_lossy().into_owned());
        let runner = Runner::new(host);
        let sub = repo.path().join("app");
        std::fs::create_dir_all(sub.join("src")).expect("mkdir");
        std::fs::write(sub.join("src/new.rs"), "x").expect("write");
        std::fs::write(sub.join("skip.log"), "x").expect("write");
        std::fs::write(repo.path().join(".gitignore"), "*.log\n").expect("write");
        std::fs::write(repo.path().join("outside.rs"), "x").expect("write");
        let init = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(repo.path())
            .status()
            .expect("git init");
        assert!(init.success());
        assert_eq!(
            runner.project_files(&sub, "", 20).await,
            ["src/", "src/new.rs"]
        );
    }
}

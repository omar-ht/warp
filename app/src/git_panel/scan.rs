//! Finds git repos under the root folders of the Git panel, and parses `git status` output.

use std::fs;
use std::path::{Path, PathBuf};

/// Repos are rarely deeper than this under a code folder, and a deep walk is slow.
pub const MAX_DEPTH: usize = 3;
/// Folders that are large and never hold a repo of their own.
const SKIPPED_DIR_NAMES: &[&str] = &["node_modules", "target", "dist", "build", "vendor"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundRepo {
    pub path: PathBuf,
    /// The path relative to its root, or the root's own name for a root that is a repo.
    pub name: String,
}

/// The parts of `git status --porcelain=v2 --branch -z` that the panel shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusSummary {
    /// `None` when HEAD is detached.
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// Changed, staged, conflicted and untracked files.
    pub changed: usize,
}

/// Reads the roots file: one folder on each line. Empty lines and lines that start with `#` are
/// skipped, and a leading `~` is the home folder.
pub fn parse_roots(text: &str, home: Option<&Path>) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| match line.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => {
                Some(home?.join(rest.trim_start_matches('/')))
            }
            _ => Some(PathBuf::from(line)),
        })
        .collect()
}

/// Walks each root to [`MAX_DEPTH`] and returns the repos, sorted by name. The walk does not go
/// into a repo, a hidden folder or a symlink.
pub fn find_repos(roots: &[PathBuf]) -> Vec<FoundRepo> {
    let mut repos = Vec::new();
    for root in roots {
        let root_name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());
        walk(root, root, &root_name, 0, &mut repos);
    }
    repos.sort_by(|a, b| a.name.cmp(&b.name));
    repos.dedup_by(|a, b| a.path == b.path);
    repos
}

fn walk(root: &Path, dir: &Path, root_name: &str, depth: usize, repos: &mut Vec<FoundRepo>) {
    if is_repo(dir) {
        let name = match dir.strip_prefix(root) {
            Ok(relative) if !relative.as_os_str().is_empty() => {
                relative.to_string_lossy().into_owned()
            }
            _ => root_name.to_owned(),
        };
        repos.push(FoundRepo {
            path: dir.to_path_buf(),
            name,
        });
        return;
    }
    if depth >= MAX_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || SKIPPED_DIR_NAMES.contains(&name.as_ref()) {
            continue;
        }
        walk(root, &entry.path(), root_name, depth + 1, repos);
    }
}

/// A `.git` folder marks a repo, and a `.git` file marks a linked worktree.
fn is_repo(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// Parses the output of `git status --porcelain=v2 --branch -z`.
pub fn parse_status(output: &str) -> StatusSummary {
    let mut summary = StatusSummary::default();
    let mut tokens = output.split('\0');
    while let Some(token) = tokens.next() {
        if let Some(header) = token.strip_prefix("# ") {
            parse_header(header, &mut summary);
        } else if token.starts_with("2 ") {
            summary.changed += 1;
            // A rename or copy entry is followed by the original path.
            tokens.next();
        } else if token.starts_with("1 ") || token.starts_with("u ") || token.starts_with("? ") {
            summary.changed += 1;
        }
    }
    summary
}

fn parse_header(header: &str, summary: &mut StatusSummary) {
    if let Some(head) = header.strip_prefix("branch.head ") {
        summary.branch = (head != "(detached)").then(|| head.to_owned());
    } else if let Some(upstream) = header.strip_prefix("branch.upstream ") {
        summary.upstream = Some(upstream.to_owned());
    } else if let Some(counts) = header.strip_prefix("branch.ab ") {
        for count in counts.split_whitespace() {
            if let Some(ahead) = count.strip_prefix('+') {
                summary.ahead = ahead.parse().unwrap_or(0);
            } else if let Some(behind) = count.strip_prefix('-') {
                summary.behind = behind.parse().unwrap_or(0);
            }
        }
    }
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;

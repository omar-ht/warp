//! Reads the hosts of an OpenSSH client config (`~/.ssh/config`).
//!
//! The parser keeps only what the SSH hosts panel shows: the alias, the target, the jump host
//! and the port forwards. It does not apply `Host *` defaults or `Match` blocks, because the
//! `ssh` command does that when it connects.

use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;

/// Stops a loop of `Include` lines.
const MAX_INCLUDE_DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForwardKind {
    Local,
    Remote,
    Dynamic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forward {
    pub kind: ForwardKind,
    /// The words after the keyword, for example `["5432", "db.internal:5432"]`.
    pub args: Vec<String>,
}

impl Forward {
    /// A short text for the panel, for example "L 5432 → db.internal:5432".
    pub fn describe(&self) -> String {
        let first = self.args.first().map(String::as_str).unwrap_or("?");
        match self.kind {
            ForwardKind::Local => match self.args.get(1) {
                Some(target) => format!("L {first} → {target}"),
                None => format!("L {first}"),
            },
            ForwardKind::Remote => match self.args.get(1) {
                Some(target) => format!("R {first} ← {target}"),
                None => format!("R {first}"),
            },
            ForwardKind::Dynamic => format!("SOCKS {first}"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SshHost {
    pub alias: String,
    pub host_name: Option<String>,
    pub user: Option<String>,
    pub port: Option<String>,
    pub proxy_jump: Option<String>,
    pub forwards: Vec<Forward>,
}

impl SshHost {
    /// True for a GitHub alias, which gives no shell. A connect then only tests the key.
    pub fn is_git_only(&self) -> bool {
        self.host_name.as_deref().is_some_and(|name| {
            let name = name.to_ascii_lowercase();
            name == "github.com" || name.ends_with(".github.com")
        })
    }

    /// The target, for example "deploy@10.0.0.5:2222".
    pub fn target(&self) -> String {
        let mut target = String::new();
        if let Some(user) = &self.user {
            target.push_str(user);
            target.push('@');
        }
        target.push_str(self.host_name.as_deref().unwrap_or(&self.alias));
        if let Some(port) = self.port.as_deref().filter(|port| *port != "22") {
            target.push(':');
            target.push_str(port);
        }
        target
    }
}

/// Splits a config line into the keyword and its words. Returns `None` for a blank line or a
/// comment.
fn split_line(line: &str) -> Option<(String, Vec<String>)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    // The keyword ends at the first space, tab or "=".
    let end = line
        .find(|c: char| c.is_whitespace() || c == '=')
        .unwrap_or(line.len());
    let keyword = line[..end].to_ascii_lowercase();
    let rest = line[end..].trim_start();
    let rest = rest.strip_prefix('=').unwrap_or(rest).trim_start();
    Some((keyword, split_words(rest)))
}

/// Splits the value part into words. Double quotes keep spaces in a word.
fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_quotes = false;
    let mut has_word = false;
    for c in text.chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                has_word = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_word {
                    words.push(std::mem::take(&mut word));
                    has_word = false;
                }
            }
            c => {
                word.push(c);
                has_word = true;
            }
        }
    }
    if has_word {
        words.push(word);
    }
    words
}

fn is_pattern(alias: &str) -> bool {
    alias.contains(['*', '?', '!'])
}

/// Parses the config text into hosts. `include` gives the text of each file of an `Include`
/// line, so that the tests need no files.
pub fn parse_config(
    text: &str,
    include: &mut dyn FnMut(&str) -> Vec<String>,
    depth: usize,
    hosts: &mut Vec<SshHost>,
) {
    // The indexes in `hosts` of the hosts of the current `Host` block.
    let mut current: Vec<usize> = Vec::new();
    for line in text.lines() {
        let Some((keyword, words)) = split_line(line) else {
            continue;
        };
        match keyword.as_str() {
            "host" => {
                current.clear();
                for alias in words.iter().filter(|alias| !is_pattern(alias)) {
                    // The first block of an alias wins, like in ssh.
                    if hosts.iter().any(|host| host.alias == *alias) {
                        continue;
                    }
                    hosts.push(SshHost {
                        alias: alias.clone(),
                        ..SshHost::default()
                    });
                    current.push(hosts.len() - 1);
                }
            }
            "match" => current.clear(),
            "include" => {
                if depth < MAX_INCLUDE_DEPTH {
                    for pattern in &words {
                        for included in include(pattern) {
                            parse_config(&included, include, depth + 1, hosts);
                        }
                    }
                }
            }
            _ => {
                for index in &current {
                    apply(&mut hosts[*index], &keyword, &words);
                }
            }
        }
    }
}

fn apply(host: &mut SshHost, keyword: &str, words: &[String]) {
    let first = || words.first().cloned();
    match keyword {
        // For one-value keywords, the first value wins, like in ssh.
        "hostname" if host.host_name.is_none() => host.host_name = first(),
        "user" if host.user.is_none() => host.user = first(),
        "port" if host.port.is_none() => host.port = first(),
        "proxyjump" if host.proxy_jump.is_none() => host.proxy_jump = first(),
        "localforward" | "remoteforward" | "dynamicforward" if !words.is_empty() => {
            let kind = match keyword {
                "localforward" => ForwardKind::Local,
                "remoteforward" => ForwardKind::Remote,
                _ => ForwardKind::Dynamic,
            };
            host.forwards.push(Forward {
                kind,
                args: words.to_vec(),
            });
        }
        _ => {}
    }
}

/// Finds the files of an `Include` pattern. A relative path is relative to `ssh_dir`. A `*` or
/// a `?` can be in the file name part.
pub fn include_files(pattern: &str, ssh_dir: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let expanded = match (pattern.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(pattern),
    };
    let path = if expanded.is_absolute() {
        expanded
    } else {
        ssh_dir.join(expanded)
    };
    let Some(file_pattern) = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        return Vec::new();
    };
    if !file_pattern.contains(['*', '?']) {
        return vec![path];
    }
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|file| {
            file.is_file()
                && file
                    .file_name()
                    .is_some_and(|name| glob_match(&file_pattern, &name.to_string_lossy()))
        })
        .collect();
    // ssh reads the files of a glob in sorted order.
    files.sort();
    files
}

/// Matches `*` (any text) and `?` (one character).
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, t));
            p += 1;
        } else if let Some((star_p, star_t)) = star {
            p = star_p + 1;
            t = star_t + 1;
            star = Some((star_p, star_t + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

/// Reads `config` and its `Include` files from the disk.
pub fn read_hosts(config: &Path, home: Option<&Path>) -> Option<Vec<SshHost>> {
    let text = std::fs::read_to_string(config).ok()?;
    let ssh_dir = config.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut include = |pattern: &str| {
        include_files(pattern, &ssh_dir, home)
            .into_iter()
            .filter_map(|file| std::fs::read_to_string(file).ok())
            .collect()
    };
    let mut hosts = Vec::new();
    parse_config(&text, &mut include, 0, &mut hosts);
    Some(hosts)
}

/// True when the alias is safe to put in a shell command with no quotes.
pub fn is_safe_alias(alias: &str) -> bool {
    !alias.is_empty()
        && !alias.starts_with('-')
        && alias
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | ':' | '+'))
}

//! Reads Claude Code session files (`~/.claude/projects/<folder>/<session-id>.jsonl`).
//!
//! A session file can be very large, so a read takes only its head (for the folder of the
//! session) and its tail (for the title and the git branch). The result keeps no message text.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;
use uuid::Uuid;

/// The first line with a `cwd` is in the first few kilobytes of each file.
const HEAD_BYTES: u64 = 64 * 1024;
/// Titles and branches are written again during a session, so the last ones are near the end.
const TAIL_BYTES: u64 = 256 * 1024;
/// The newest sessions are the useful ones. The limit keeps a scan short.
pub const MAX_SESSIONS: usize = 300;
/// Headless runs (`claude -p`) use this entry point. Only interactive sessions are listed.
const HEADLESS_ENTRYPOINT: &str = "sdk-cli";
/// Project folders of tools that run many headless sessions. They are skipped before any read.
const SKIPPED_PROJECT_DIR_PARTS: &[&str] = &["claude-mem"];
const TEMP_DIR_PREFIXES: &[&str] = &["/tmp/", "/private/tmp/", "/private/var/", "/var/folders/"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    /// A valid UUID, because it goes into a shell command.
    pub id: String,
    pub cwd: PathBuf,
    pub title: Option<String>,
    pub git_branch: Option<String>,
    pub modified: SystemTime,
}

/// The sessions of one folder, newest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectGroup {
    pub cwd: PathBuf,
    pub cwd_exists: bool,
    pub sessions: Vec<SessionInfo>,
}

/// Read results by file. An entry is valid while the size and the modification time of its file
/// stay the same. `None` marks a file that is not a listed session.
pub type SessionCache = HashMap<PathBuf, CachedSession>;

#[derive(Clone, Debug)]
pub struct CachedSession {
    modified: SystemTime,
    len: u64,
    info: Option<SessionInfo>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LineFields {
    cwd: Option<String>,
    entrypoint: Option<String>,
    git_branch: Option<String>,
    ai_title: Option<String>,
    custom_title: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HeadInfo {
    pub cwd: PathBuf,
    pub headless: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TailInfo {
    pub title: Option<String>,
    pub git_branch: Option<String>,
}

/// Finds the folder of the session in the first lines of a file.
pub fn parse_head(text: &str) -> Option<HeadInfo> {
    text.lines()
        .filter(|line| line.contains("\"cwd\""))
        .filter_map(|line| serde_json::from_str::<LineFields>(line).ok())
        .find_map(|fields| {
            let cwd = fields.cwd.filter(|cwd| !cwd.is_empty())?;
            Some(HeadInfo {
                cwd: PathBuf::from(cwd),
                headless: fields.entrypoint.as_deref() == Some(HEADLESS_ENTRYPOINT),
            })
        })
}

/// Finds the last title and the last git branch in the end of a file. A title that the user set
/// wins over a title that Claude wrote.
pub fn parse_tail(text: &str) -> TailInfo {
    let mut custom_title = None;
    let mut ai_title = None;
    let mut git_branch = None;
    for line in text.lines() {
        let has_title = line.contains("\"customTitle\"") || line.contains("\"aiTitle\"");
        if !has_title && !line.contains("\"gitBranch\"") {
            continue;
        }
        let Ok(fields) = serde_json::from_str::<LineFields>(line) else {
            continue;
        };
        let non_empty = |value: Option<String>| value.filter(|value| !value.trim().is_empty());
        if let Some(title) = non_empty(fields.custom_title) {
            custom_title = Some(title);
        }
        if let Some(title) = non_empty(fields.ai_title) {
            ai_title = Some(title);
        }
        if let Some(branch) = non_empty(fields.git_branch) {
            git_branch = Some(branch);
        }
    }
    TailInfo {
        title: custom_title.or(ai_title),
        git_branch,
    }
}

pub fn is_listed_folder(cwd: &Path) -> bool {
    let cwd = cwd.to_string_lossy();
    !TEMP_DIR_PREFIXES
        .iter()
        .any(|prefix| cwd.starts_with(prefix) || cwd == prefix.trim_end_matches('/'))
}

/// Reads the head and the tail of one session file. Returns `None` for a file that is not an
/// interactive session in a listed folder.
fn read_session(path: &Path, modified: SystemTime, len: u64) -> Option<SessionInfo> {
    let id = path.file_stem()?.to_str()?;
    Uuid::parse_str(id).ok()?;
    let mut file = File::open(path).ok()?;

    let head = read_chunk(&mut file, 0, HEAD_BYTES.min(len)).ok()?;
    let head = parse_head(complete_lines(&head, false))?;
    if head.headless || !is_listed_folder(&head.cwd) {
        return None;
    }

    let tail_start = len.saturating_sub(TAIL_BYTES);
    let tail = read_chunk(&mut file, tail_start, len - tail_start).ok()?;
    let tail = parse_tail(complete_lines(&tail, tail_start > 0));

    Some(SessionInfo {
        id: id.to_owned(),
        cwd: head.cwd,
        title: tail.title,
        git_branch: tail.git_branch,
        modified,
    })
}

fn read_chunk(file: &mut File, start: u64, len: u64) -> std::io::Result<String> {
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(len).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Drops the partial lines at the cuts of a chunk: the first line when the chunk does not start
/// at the start of the file, and the last line when it has no line end.
pub fn complete_lines(chunk: &str, cut_at_start: bool) -> &str {
    let start = if cut_at_start {
        chunk.find('\n').map_or(chunk.len(), |index| index + 1)
    } else {
        0
    };
    let end = chunk
        .rfind('\n')
        .map_or(start, |index| index + 1)
        .max(start);
    &chunk[start..end]
}

/// Lists the newest interactive sessions under `projects_dir`. Files that did not change since
/// the last scan come from `cache`. Returns the sessions and the new cache.
pub fn scan(projects_dir: &Path, cache: SessionCache) -> (Vec<SessionInfo>, SessionCache) {
    let mut files = Vec::new();
    let Ok(project_dirs) = fs::read_dir(projects_dir) else {
        return (Vec::new(), SessionCache::new());
    };
    for project_dir in project_dirs.flatten() {
        let name = project_dir.file_name();
        let name = name.to_string_lossy();
        if SKIPPED_PROJECT_DIR_PARTS
            .iter()
            .any(|part| name.contains(part))
        {
            continue;
        }
        let Ok(entries) = fs::read_dir(project_dir.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_none_or(|extension| extension != "jsonl")
            {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            files.push((path, modified, metadata.len()));
        }
    }
    files.sort_by_key(|file| Reverse(file.1));

    let mut new_cache = SessionCache::new();
    let mut sessions = Vec::new();
    for (path, modified, len) in files {
        if sessions.len() >= MAX_SESSIONS {
            break;
        }
        let info = match cache.get(&path) {
            Some(cached) if cached.modified == modified && cached.len == len => cached.info.clone(),
            _ => read_session(&path, modified, len),
        };
        if let Some(info) = &info {
            sessions.push(info.clone());
        }
        new_cache.insert(
            path,
            CachedSession {
                modified,
                len,
                info,
            },
        );
    }
    (sessions, new_cache)
}

/// Groups sessions by folder. The folder with the newest session comes first, and the sessions of
/// each folder are newest first.
pub fn group_by_folder(
    mut sessions: Vec<SessionInfo>,
    folder_exists: impl Fn(&Path) -> bool,
) -> Vec<ProjectGroup> {
    sessions.sort_by_key(|session| Reverse(session.modified));
    let mut groups: Vec<ProjectGroup> = Vec::new();
    let mut index_by_cwd: HashMap<PathBuf, usize> = HashMap::new();
    for session in sessions {
        match index_by_cwd.get(&session.cwd) {
            Some(&index) => groups[index].sessions.push(session),
            None => {
                index_by_cwd.insert(session.cwd.clone(), groups.len());
                groups.push(ProjectGroup {
                    cwd_exists: folder_exists(&session.cwd),
                    cwd: session.cwd.clone(),
                    sessions: vec![session],
                });
            }
        }
    }
    groups
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;

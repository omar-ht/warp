//! The session archive (fork only). When a terminal tab closes for good, Warp deletes its saved
//! blocks. Just before that, this module writes the commands and their output to a plain-text
//! file, so that the user can search closed tabs later (`warp-archive search <text>`).
//!
//! - The folder is `~/.local/share/warp-fork/archive/YYYY-MM-DD/`. Only the user can read it.
//! - Files older than [`KEEP_DAYS`] days are removed when a new file is written.
//! - The file `~/.config/warp-fork/no-archive` turns the archive off.
//! - Warp saves only the last 100 blocks of a session, and only when session restore is on.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ::persistence::model::Block;
use ::persistence::schema;
use anyhow::Context as _;
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use diesel::prelude::*;
use diesel::sqlite::SqliteConnection;
use regex::Regex;
use std::sync::LazyLock;

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;

/// The archive folder, relative to the home folder.
pub const ARCHIVE_DIR: &str = ".local/share/warp-fork/archive";
/// When this file exists, nothing is archived. Relative to the home folder.
pub const OFF_SWITCH: &str = ".config/warp-fork/no-archive";
/// The number of days that an archive file stays.
pub const KEEP_DAYS: i64 = 30;
/// The most output text of one block in the file. Longer output keeps its start and its end.
const MAX_BLOCK_OUTPUT: usize = 256 * 1024;

static ANSI_ESCAPE: LazyLock<Regex> = LazyLock::new(|| {
    // CSI sequences, OSC sequences (ended by BEL or ST), and other two-byte escapes.
    Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-Z\\-_]")
        .expect("the ANSI regex is valid")
});

/// One block, as the archive needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchivedBlock {
    pub command: String,
    pub output: String,
    pub pwd: Option<String>,
    pub exit_code: i32,
    pub start: Option<DateTime<Local>>,
    pub end: Option<DateTime<Local>>,
}

impl ArchivedBlock {
    fn from_row(block: Block) -> Self {
        let local = |ts: NaiveDateTime| Utc.from_utc_datetime(&ts).with_timezone(&Local);
        Self {
            command: plain_text(&block.stylized_command),
            output: plain_text(&block.stylized_output),
            pwd: block.pwd,
            exit_code: block.exit_code,
            start: block.start_ts.map(local),
            end: block.completed_ts.map(local),
        }
    }
}

/// Removes the terminal escapes and the carriage returns from saved block text.
pub fn plain_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = ANSI_ESCAPE.replace_all(&text, "");
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Keeps the start and the end of a long output.
fn shorten(output: &str) -> String {
    if output.len() <= MAX_BLOCK_OUTPUT {
        return output.to_owned();
    }
    let half = MAX_BLOCK_OUTPUT / 2;
    let mut start = half;
    while !output.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = output.len() - half;
    while !output.is_char_boundary(end) {
        end += 1;
    }
    format!(
        "{}\n[… {} bytes not kept …]\n{}",
        &output[..start],
        end - start,
        &output[end..]
    )
}

fn format_duration(start: DateTime<Local>, end: DateTime<Local>) -> String {
    let seconds = (end - start).num_milliseconds().max(0) as f64 / 1000.;
    if seconds < 60. {
        format!("{seconds:.1}s")
    } else {
        let whole = seconds as i64;
        format!("{}m {}s", whole / 60, whole % 60)
    }
}

/// Writes the text of an archive file. Returns `None` when no block has a command.
pub fn render(blocks: &[ArchivedBlock], closed_at: DateTime<Local>) -> Option<String> {
    let blocks: Vec<&ArchivedBlock> = blocks
        .iter()
        .filter(|block| !block.command.trim().is_empty())
        .collect();
    let last = blocks.last()?;
    let mut text = String::new();
    let _ = writeln!(text, "# Closed tab, {}", closed_at.format("%Y-%m-%d %H:%M"));
    if let Some(pwd) = &last.pwd {
        let _ = writeln!(text, "# Last folder: {pwd}");
    }
    let _ = writeln!(text, "# Commands: {}", blocks.len());
    for block in blocks {
        let mut header = Vec::new();
        if let Some(start) = block.start {
            header.push(start.format("%H:%M:%S").to_string());
        }
        if let Some(pwd) = &block.pwd {
            header.push(pwd.clone());
        }
        header.push(format!("exit {}", block.exit_code));
        if let (Some(start), Some(end)) = (block.start, block.end) {
            header.push(format_duration(start, end));
        }
        let _ = writeln!(text, "\n## {}", header.join(" · "));
        let _ = writeln!(text, "$ {}", block.command.trim_end());
        let output = shorten(block.output.trim_end());
        if !output.is_empty() {
            let _ = writeln!(text, "{output}");
        }
    }
    Some(text)
}

/// The file of a closed tab, for example `2026-12-23/140501-1a2b3c4d.txt`.
pub fn file_path(root: &Path, pane_id: &[u8], closed_at: DateTime<Local>) -> PathBuf {
    let short_id: String = pane_id
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    root.join(closed_at.format("%Y-%m-%d").to_string())
        .join(format!("{}-{short_id}.txt", closed_at.format("%H%M%S")))
}

/// The day folders that are older than [`KEEP_DAYS`] days on `today`.
pub fn expired_day_folders(names: &[String], today: NaiveDate) -> Vec<String> {
    names
        .iter()
        .filter(|name| {
            NaiveDate::parse_from_str(name, "%Y-%m-%d")
                .is_ok_and(|day| (today - day).num_days() > KEEP_DAYS)
        })
        .cloned()
        .collect()
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn write_private_file(path: &Path, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write as _;
    options.open(path)?.write_all(text.as_bytes())
}

fn remove_expired(root: &Path, today: NaiveDate) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    for name in expired_day_folders(&names, today) {
        if let Err(err) = std::fs::remove_dir_all(root.join(&name)) {
            log::warn!("Could not remove an old archive folder: {err}");
        }
    }
}

/// Writes the blocks of the pane to an archive file under `home`. It reads the blocks before
/// Warp deletes them. It does nothing when the off switch exists or the pane has no commands.
pub fn archive_pane(
    conn: &mut SqliteConnection,
    pane_id: &[u8],
    home: &Path,
) -> anyhow::Result<Option<PathBuf>> {
    if home.join(OFF_SWITCH).exists() {
        return Ok(None);
    }
    use schema::blocks::dsl;
    let rows: Vec<Block> = dsl::blocks
        .filter(dsl::pane_leaf_uuid.eq(pane_id.to_vec()))
        .filter(dsl::did_execute.eq(true))
        .filter(dsl::is_background.ne(true))
        .order(dsl::id.asc())
        .select(Block::as_select())
        .load::<Block>(conn)
        .context("could not read the blocks to archive")?;
    let blocks: Vec<ArchivedBlock> = rows.into_iter().map(ArchivedBlock::from_row).collect();
    let closed_at = Local::now();
    let Some(text) = render(&blocks, closed_at) else {
        return Ok(None);
    };
    let root = home.join(ARCHIVE_DIR);
    let path = file_path(&root, pane_id, closed_at);
    create_private_dir(&root).context("could not make the archive folder")?;
    if let Some(day_dir) = path.parent() {
        create_private_dir(day_dir).context("could not make the archive day folder")?;
    }
    write_private_file(&path, &text).context("could not write the archive file")?;
    remove_expired(&root, closed_at.date_naive());
    Ok(Some(path))
}

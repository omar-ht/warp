use std::path::Path;

use chrono::{Local, NaiveDate, TimeZone};

use super::{
    ArchivedBlock, KEEP_DAYS, MAX_BLOCK_OUTPUT, expired_day_folders, file_path, plain_text, render,
    shorten,
};

fn block(command: &str, output: &str) -> ArchivedBlock {
    ArchivedBlock {
        command: command.to_owned(),
        output: output.to_owned(),
        pwd: Some("/work/api".to_owned()),
        exit_code: 0,
        start: Some(Local.with_ymd_and_hms(2026, 1, 5, 9, 30, 0).unwrap()),
        end: Some(Local.with_ymd_and_hms(2026, 1, 5, 9, 30, 2).unwrap()),
    }
}

#[test]
fn plain_text_removes_escapes_and_carriage_returns() {
    let raw = b"\x1b[1;32mok\x1b[0m\r\n\x1b]0;title\x07done\rx";
    assert_eq!(plain_text(raw), "ok\ndone\nx");
}

#[test]
fn render_writes_a_header_and_each_command() {
    let closed_at = Local.with_ymd_and_hms(2026, 1, 5, 10, 0, 0).unwrap();
    let mut failed = block("make test", "1 failed\n");
    failed.exit_code = 2;
    let text = render(&[block("git status", "clean\n"), failed], closed_at).expect("text");
    assert!(
        text.starts_with("# Closed tab, 2026-01-05 10:00\n"),
        "{text}"
    );
    assert!(text.contains("# Last folder: /work/api\n"), "{text}");
    assert!(text.contains("# Commands: 2\n"), "{text}");
    assert!(
        text.contains("## 09:30:00 · /work/api · exit 0 · 2.0s\n$ git status\nclean\n"),
        "{text}"
    );
    assert!(text.contains("exit 2"), "{text}");
}

#[test]
fn render_skips_empty_commands_and_gives_none_for_no_commands() {
    let closed_at = Local::now();
    assert_eq!(render(&[block("  ", "x")], closed_at), None);
    assert_eq!(render(&[], closed_at), None);
    let text = render(&[block("", "x"), block("ls", "")], closed_at).expect("text");
    assert!(text.contains("# Commands: 1\n"), "{text}");
}

#[test]
fn long_output_keeps_the_start_and_the_end() {
    let output = format!("START{}END", "é".repeat(MAX_BLOCK_OUTPUT));
    let short = shorten(&output);
    assert!(short.starts_with("START"));
    assert!(short.ends_with("END"));
    assert!(short.contains("bytes not kept"));
    assert!(short.len() < MAX_BLOCK_OUTPUT + 100);
}

#[test]
fn the_file_name_has_the_day_the_time_and_the_pane() {
    let closed_at = Local.with_ymd_and_hms(2026, 12, 23, 14, 5, 1).unwrap();
    let path = file_path(Path::new("/a"), &[0x1a, 0x2b, 0x3c, 0x4d, 0x5e], closed_at);
    assert_eq!(path, Path::new("/a/2026-12-23/140501-1a2b3c4d.txt"));
}

#[test]
fn only_old_day_folders_expire() {
    let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    let old = (today - chrono::Duration::days(KEEP_DAYS + 1))
        .format("%Y-%m-%d")
        .to_string();
    let edge = (today - chrono::Duration::days(KEEP_DAYS))
        .format("%Y-%m-%d")
        .to_string();
    let names = vec![
        old.clone(),
        edge,
        "2026-12-23".to_owned(),
        "notes".to_owned(),
    ];
    assert_eq!(expired_day_folders(&names, today), vec![old]);
}

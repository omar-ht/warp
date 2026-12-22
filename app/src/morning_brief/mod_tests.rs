use std::path::PathBuf;

use super::ScriptOutput;

fn output(code: Option<i32>, stdout: &str, stderr: &str) -> ScriptOutput {
    ScriptOutput {
        code,
        stdout: stdout.to_owned(),
        stderr: stderr.to_owned(),
    }
}

#[test]
fn into_path_uses_the_last_non_empty_line() {
    let path = output(Some(0), "progress\n/tmp/brief/2026-12-22.md\n\n", "")
        .into_path()
        .unwrap();
    assert_eq!(path, PathBuf::from("/tmp/brief/2026-12-22.md"));
}

#[test]
fn into_path_fails_on_empty_output() {
    assert!(output(Some(0), "\n  \n", "").into_path().is_err());
}

#[test]
fn into_path_fails_with_the_script_error_text() {
    let err = output(Some(1), "", "morning-brief: claude returned no brief.\n")
        .into_path()
        .unwrap_err();
    assert_eq!(err.to_string(), "morning-brief: claude returned no brief.");
}

#[test]
fn error_text_names_the_exit_code_when_stderr_is_empty() {
    assert_eq!(
        output(Some(143), "", "").error_text(),
        "The morning-brief command exited with code Some(143)."
    );
}

#[test]
fn into_text_trims_the_standup_block() {
    let text = output(Some(0), "\nYesterday: a\nToday: b\nBlockers: none\n\n", "")
        .into_text()
        .unwrap();
    assert_eq!(text, "Yesterday: a\nToday: b\nBlockers: none");
}

#[test]
fn into_text_fails_with_the_script_error_text() {
    let err = output(Some(3), "", "Today's brief has no Standup block.\n")
        .into_text()
        .unwrap_err();
    assert_eq!(err.to_string(), "Today's brief has no Standup block.");
}

#[test]
fn into_text_fails_on_empty_output() {
    assert!(output(Some(0), " \n", "").into_text().is_err());
}

#[test]
fn into_report_path_names_a_busy_run() {
    let err = output(
        Some(2),
        "",
        "morning-brief: another run is busy (/x/.lock).\n",
    )
    .into_report_path()
    .unwrap_err();
    assert_eq!(err.to_string(), super::BUSY_TEXT);
}

#[test]
fn into_report_path_returns_the_report_path() {
    let path = output(Some(0), "/tmp/brief/wrapup-2026-12-22.md\n", "")
        .into_report_path()
        .unwrap();
    assert_eq!(path, PathBuf::from("/tmp/brief/wrapup-2026-12-22.md"));
}

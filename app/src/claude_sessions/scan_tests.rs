use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::*;

const SESSION_ID: &str = "0b6f3a4e-2c1d-4e5f-8a9b-0c1d2e3f4a5b";

fn session(id: &str, cwd: &str, age_secs: u64) -> SessionInfo {
    SessionInfo {
        id: id.to_owned(),
        cwd: PathBuf::from(cwd),
        title: None,
        git_branch: None,
        modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 - age_secs),
    }
}

#[test]
fn head_gives_the_first_folder_and_the_entry_point() {
    let text = concat!(
        "{\"type\":\"mode\",\"mode\":\"normal\"}\n",
        "{\"type\":\"user\",\"cwd\":\"/work/core\",\"entrypoint\":\"cli\"}\n",
        "{\"type\":\"user\",\"cwd\":\"/work/other\",\"entrypoint\":\"cli\"}\n",
    );
    assert_eq!(
        parse_head(text),
        Some(HeadInfo {
            cwd: PathBuf::from("/work/core"),
            headless: false,
        })
    );
}

#[test]
fn head_marks_headless_runs() {
    let text = "{\"type\":\"user\",\"cwd\":\"/work\",\"entrypoint\":\"sdk-cli\"}\n";
    assert!(parse_head(text).is_some_and(|head| head.headless));
}

#[test]
fn head_without_a_folder_gives_nothing() {
    assert_eq!(parse_head("{\"type\":\"mode\"}\nnot json\n"), None);
}

#[test]
fn tail_keeps_the_last_values_and_prefers_the_custom_title() {
    let text = concat!(
        "{\"type\":\"ai-title\",\"aiTitle\":\"First title\"}\n",
        "{\"type\":\"user\",\"gitBranch\":\"main\"}\n",
        "{\"type\":\"custom-title\",\"customTitle\":\"My title\"}\n",
        "{\"type\":\"ai-title\",\"aiTitle\":\"Second title\"}\n",
        "{\"type\":\"user\",\"gitBranch\":\"feat/x\"}\n",
        "{\"type\":\"user\",\"gitBranch\":\"\"}\n",
    );
    assert_eq!(
        parse_tail(text),
        TailInfo {
            title: Some("My title".to_owned()),
            git_branch: Some("feat/x".to_owned()),
        }
    );
}

#[test]
fn tail_uses_the_ai_title_when_no_custom_title_exists() {
    let text = "{\"type\":\"ai-title\",\"aiTitle\":\"Fix the login\"}\n";
    assert_eq!(parse_tail(text).title.as_deref(), Some("Fix the login"));
}

#[test]
fn complete_lines_drops_the_partial_lines_at_the_cuts() {
    assert_eq!(
        complete_lines("ial\nfull 1\nfull 2\npart", true),
        "full 1\nfull 2\n"
    );
    assert_eq!(complete_lines("full 1\npart", false), "full 1\n");
    assert_eq!(complete_lines("no line end", true), "");
    assert_eq!(complete_lines("no line end", false), "");
}

#[test]
fn temporary_folders_are_not_listed() {
    assert!(!is_listed_folder(Path::new("/private/tmp/test")));
    assert!(!is_listed_folder(Path::new("/var/folders/ab/T")));
    assert!(!is_listed_folder(Path::new("/tmp")));
    assert!(is_listed_folder(Path::new("/Users/me/work")));
}

#[test]
fn groups_are_ordered_by_the_newest_session() {
    let sessions = vec![
        session("a", "/work/old", 300),
        session("b", "/work/new", 100),
        session("c", "/work/old", 50),
        session("d", "/work/new", 200),
    ];
    let groups = group_by_folder(sessions, |cwd| cwd != Path::new("/work/new"));
    let order: Vec<_> = groups
        .iter()
        .map(|group| {
            let ids: Vec<_> = group.sessions.iter().map(|s| s.id.as_str()).collect();
            (
                group.cwd.to_string_lossy().into_owned(),
                group.cwd_exists,
                ids,
            )
        })
        .collect();
    assert_eq!(
        order,
        vec![
            ("/work/old".to_owned(), true, vec!["c", "a"]),
            ("/work/new".to_owned(), false, vec!["b", "d"]),
        ]
    );
}

#[test]
fn scan_lists_interactive_sessions_and_skips_the_others() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("-work-core");
    let skipped = root.path().join("-x-claude-mem-observer");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(&skipped).unwrap();

    let interactive = concat!(
        "{\"type\":\"user\",\"cwd\":\"/work/core\",\"entrypoint\":\"cli\",\"gitBranch\":\"main\"}\n",
        "{\"type\":\"ai-title\",\"aiTitle\":\"Fix the build\"}\n",
    );
    let headless = "{\"type\":\"user\",\"cwd\":\"/work/core\",\"entrypoint\":\"sdk-cli\"}\n";
    fs::write(project.join(format!("{SESSION_ID}.jsonl")), interactive).unwrap();
    fs::write(
        project.join("1c2d3e4f-0000-4000-8000-000000000001.jsonl"),
        headless,
    )
    .unwrap();
    fs::write(project.join("not-a-uuid.jsonl"), interactive).unwrap();
    fs::write(
        skipped.join("1c2d3e4f-0000-4000-8000-000000000002.jsonl"),
        interactive,
    )
    .unwrap();

    let (sessions, cache) = scan(root.path(), SessionCache::new());
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, SESSION_ID);
    assert_eq!(sessions[0].cwd, PathBuf::from("/work/core"));
    assert_eq!(sessions[0].title.as_deref(), Some("Fix the build"));
    assert_eq!(sessions[0].git_branch.as_deref(), Some("main"));
    // The skipped project folder is never read, so it is not in the cache.
    assert_eq!(cache.len(), 3);

    let (again, _) = scan(root.path(), cache);
    assert_eq!(again, sessions);
}

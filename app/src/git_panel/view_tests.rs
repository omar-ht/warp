use super::*;

fn status(changed: usize, upstream: bool, ahead: u32, behind: u32) -> StatusSummary {
    StatusSummary {
        branch: Some("main".to_owned()),
        upstream: upstream.then(|| "origin/main".to_owned()),
        ahead,
        behind,
        changed,
    }
}

#[test]
fn a_clean_repo_in_sync() {
    assert_eq!(
        describe_status(Some(&status(0, true, 0, 0)), Some("2 days ago".to_owned())),
        "main  ·  clean  ·  in sync  ·  last commit 2 days ago"
    );
}

#[test]
fn a_repo_with_changes_ahead_and_behind() {
    assert_eq!(
        describe_status(Some(&status(3, true, 2, 1)), None),
        "main  ·  3 changed  ·  ↑2 ↓1"
    );
    assert_eq!(
        describe_status(Some(&status(0, true, 0, 4)), None),
        "main  ·  clean  ·  ↓4"
    );
}

#[test]
fn a_detached_head_without_an_upstream() {
    let detached = StatusSummary {
        branch: None,
        ..status(0, false, 0, 0)
    };
    assert_eq!(
        describe_status(Some(&detached), None),
        "detached HEAD  ·  clean  ·  no upstream"
    );
}

#[test]
fn a_failed_status() {
    assert_eq!(
        describe_status(None, Some("1 hour ago".to_owned())),
        "git status failed  ·  last commit 1 hour ago"
    );
}

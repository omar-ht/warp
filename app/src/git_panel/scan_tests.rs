use std::fs;
use std::path::{Path, PathBuf};

use super::*;

#[test]
fn roots_file_skips_comments_and_expands_the_home_folder() {
    let text = "# my code\n~/code\n\n  /srv/repos  \n~\n~other\n";
    assert_eq!(
        parse_roots(text, Some(Path::new("/home/me"))),
        vec![
            PathBuf::from("/home/me/code"),
            PathBuf::from("/srv/repos"),
            PathBuf::from("/home/me"),
            PathBuf::from("~other"),
        ]
    );
}

#[test]
fn roots_with_a_tilde_are_dropped_when_the_home_folder_is_unknown() {
    assert_eq!(
        parse_roots("~/code\n/srv\n", None),
        vec![PathBuf::from("/srv")]
    );
}

#[test]
fn status_of_a_branch_with_an_upstream_and_changes() {
    let output = [
        "# branch.oid 1234",
        "# branch.head feat/x",
        "# branch.upstream origin/feat/x",
        "# branch.ab +2 -3",
        "1 .M N... 100644 100644 100644 aaa bbb src/a.rs",
        "2 R. N... 100644 100644 100644 aaa bbb R100 src/new.rs",
        "src/old.rs",
        "u UU N... 100644 100644 100644 100644 aaa bbb ccc src/c.rs",
        "? notes.txt",
        "",
    ]
    .join("\0");
    assert_eq!(
        parse_status(&output),
        StatusSummary {
            branch: Some("feat/x".to_owned()),
            upstream: Some("origin/feat/x".to_owned()),
            ahead: 2,
            behind: 3,
            changed: 4,
        }
    );
}

#[test]
fn status_of_a_detached_head_without_an_upstream() {
    let output = "# branch.oid 1234\0# branch.head (detached)\0";
    assert_eq!(parse_status(output), StatusSummary::default());
}

#[test]
fn a_rename_counts_once_even_when_its_old_path_looks_like_an_entry() {
    let output = "2 R. N... 100644 100644 100644 aaa bbb R100 new\0? old\0";
    assert_eq!(parse_status(output).changed, 1);
}

#[test]
fn find_repos_stops_at_repos_and_skips_hidden_and_build_folders() {
    let root = tempfile::tempdir().unwrap();
    let make_repo = |relative: &str| {
        fs::create_dir_all(root.path().join(relative).join(".git")).unwrap();
    };
    make_repo("app");
    make_repo("app/nested");
    make_repo("group/service");
    make_repo(".hidden/repo");
    make_repo("node_modules/pkg");
    make_repo("a/b/c/too-deep");
    fs::create_dir_all(root.path().join("worktree")).unwrap();
    fs::write(root.path().join("worktree/.git"), "gitdir: /x\n").unwrap();

    let names: Vec<_> = find_repos(&[root.path().to_path_buf()])
        .into_iter()
        .map(|repo| repo.name)
        .collect();
    assert_eq!(names, vec!["app", "group/service", "worktree"]);
}

#[test]
fn a_root_that_is_a_repo_uses_its_own_name() {
    let root = tempfile::tempdir().unwrap();
    let repo = root.path().join("solo");
    fs::create_dir_all(repo.join(".git")).unwrap();
    let repos = find_repos(std::slice::from_ref(&repo));
    assert_eq!(
        repos,
        vec![FoundRepo {
            path: repo,
            name: "solo".to_owned(),
        }]
    );
}

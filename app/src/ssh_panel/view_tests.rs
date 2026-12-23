use super::build_row;
use crate::ssh_panel::parse::{Forward, ForwardKind, SshHost};

#[test]
fn a_row_shows_the_target_the_jump_host_and_the_forwards() {
    let host = SshHost {
        alias: "box".to_owned(),
        host_name: Some("10.0.0.5".to_owned()),
        user: Some("deploy".to_owned()),
        port: None,
        proxy_jump: Some("bastion".to_owned()),
        forwards: vec![Forward {
            kind: ForwardKind::Local,
            args: vec!["5432".to_owned(), "db:5432".to_owned()],
        }],
    };
    let row = build_row(&host);
    assert_eq!(row.name, "box");
    assert_eq!(
        row.detail,
        "deploy@10.0.0.5  ·  via bastion  ·  L 5432 → db:5432"
    );
    assert_eq!(row.connect.as_deref(), Some("ssh box"));
    assert_eq!(
        row.tunnel.as_deref(),
        Some("ssh -N -o ExitOnForwardFailure=yes box")
    );
}

#[test]
fn a_host_with_no_forwards_has_no_tunnel() {
    let host = SshHost {
        alias: "plain".to_owned(),
        ..SshHost::default()
    };
    let row = build_row(&host);
    assert_eq!(row.detail, "plain");
    assert_eq!(row.tunnel, None);
}

#[test]
fn an_unsafe_alias_has_no_click() {
    let host = SshHost {
        alias: "my box".to_owned(),
        forwards: vec![Forward {
            kind: ForwardKind::Dynamic,
            args: vec!["1080".to_owned()],
        }],
        ..SshHost::default()
    };
    let row = build_row(&host);
    assert_eq!(row.connect, None);
    assert_eq!(row.tunnel, None);
    assert!(row.detail.ends_with("the alias is not safe for a click"));
}

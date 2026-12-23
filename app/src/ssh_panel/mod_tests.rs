use super::connect_command;
use super::parse::{Forward, ForwardKind, SshHost};

fn host(alias: &str, host_name: &str) -> SshHost {
    SshHost {
        alias: alias.to_owned(),
        host_name: Some(host_name.to_owned()),
        ..SshHost::default()
    }
}

#[test]
fn a_box_connects_with_a_shell() {
    let host = host("box", "10.0.0.5");
    assert_eq!(connect_command(&host, false).as_deref(), Some("ssh box"));
}

#[test]
fn a_github_alias_only_tests_the_key() {
    let host = host("gh-work", "ssh.github.com");
    assert_eq!(
        connect_command(&host, false).as_deref(),
        Some("ssh -T gh-work")
    );
}

#[test]
fn a_tunnel_opens_the_forwards_with_no_shell() {
    let mut host = host("db", "10.0.0.6");
    host.forwards.push(Forward {
        kind: ForwardKind::Local,
        args: vec!["5432".to_owned(), "localhost:5432".to_owned()],
    });
    assert_eq!(
        connect_command(&host, true).as_deref(),
        Some("ssh -N -o ExitOnForwardFailure=yes db")
    );
}

#[test]
fn an_unsafe_alias_gives_no_command() {
    let host = host("a;rm -rf x", "h");
    assert_eq!(connect_command(&host, false), None);
}

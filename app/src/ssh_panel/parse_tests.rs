use std::path::Path;

use super::{ForwardKind, SshHost, glob_match, include_files, is_safe_alias, parse_config};

fn parse(text: &str) -> Vec<SshHost> {
    let mut hosts = Vec::new();
    parse_config(text, &mut |_| Vec::new(), 0, &mut hosts);
    hosts
}

#[test]
fn reads_hosts_targets_and_forwards() {
    let hosts = parse(
        r#"
# A comment
Host *
    User nobody

Host box-staging staging
    HostName 10.0.0.5
    User deploy
    Port 2222
    ProxyJump bastion
    LocalForward 5432 db.internal:5432
    LocalForward=127.0.0.1:8080 localhost:80
    DynamicForward 1080
    RemoteForward 9000 localhost:3000

Host bastion
  hostname bastion.example.com
"#,
    );
    let aliases: Vec<&str> = hosts.iter().map(|host| host.alias.as_str()).collect();
    assert_eq!(aliases, ["box-staging", "staging", "bastion"]);

    let staging = &hosts[0];
    assert_eq!(staging.target(), "deploy@10.0.0.5:2222");
    assert_eq!(staging.proxy_jump.as_deref(), Some("bastion"));
    let forwards: Vec<String> = staging.forwards.iter().map(|f| f.describe()).collect();
    assert_eq!(
        forwards,
        [
            "L 5432 → db.internal:5432",
            "L 127.0.0.1:8080 → localhost:80",
            "SOCKS 1080",
            "R 9000 ← localhost:3000",
        ]
    );
    // Both aliases of one Host line get the settings.
    assert_eq!(hosts[1].forwards.len(), 4);
    assert_eq!(hosts[2].target(), "bastion.example.com");
}

#[test]
fn the_first_value_and_the_first_block_win() {
    let hosts =
        parse("Host a\n  HostName one\n  HostName two\nHost a\n  HostName three\n  User x\n");
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0].host_name.as_deref(), Some("one"));
    // The second block of "a" is ignored, so its user does not apply.
    assert_eq!(hosts[0].user, None);
}

#[test]
fn match_blocks_and_patterns_are_skipped() {
    let hosts = parse("Host a *.corp !b\n  User me\nMatch host a\n  User other\n");
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0].user.as_deref(), Some("me"));
}

#[test]
fn quoted_values_keep_spaces() {
    let hosts = parse("Host \"my box\"\n  HostName example.com\n");
    assert_eq!(hosts[0].alias, "my box");
    assert!(!is_safe_alias(&hosts[0].alias));
}

#[test]
fn port_22_is_not_shown() {
    let hosts = parse("Host a\n  HostName h\n  Port 22\n");
    assert_eq!(hosts[0].target(), "h");
}

#[test]
fn github_aliases_are_git_only() {
    let hosts = parse("Host gh-work\n  HostName ssh.github.com\nHost box\n  HostName 10.0.0.1\n");
    assert!(hosts[0].is_git_only());
    assert!(!hosts[1].is_git_only());
}

#[test]
fn includes_are_read_and_loops_stop() {
    let mut hosts = Vec::new();
    let mut calls = 0;
    parse_config(
        "Include extra/*.conf\nHost main\n",
        &mut |pattern| {
            calls += 1;
            assert_eq!(pattern, "extra/*.conf");
            // The included file includes itself again.
            vec!["Host inc\n  HostName h\nInclude extra/*.conf\n".to_owned()]
        },
        0,
        &mut hosts,
    );
    let aliases: Vec<&str> = hosts.iter().map(|host| host.alias.as_str()).collect();
    assert_eq!(aliases, ["inc", "main"]);
    assert_eq!(calls, 8);
}

#[test]
fn dynamic_forward_kind() {
    let hosts = parse("Host a\n  DynamicForward 1080\n");
    assert_eq!(hosts[0].forwards[0].kind, ForwardKind::Dynamic);
}

#[test]
fn glob_matching() {
    assert!(glob_match("*.conf", "work.conf"));
    assert!(glob_match("box-?", "box-1"));
    assert!(!glob_match("*.conf", "work.txt"));
    assert!(glob_match("*", "anything"));
    assert!(!glob_match("a*b", "ac"));
}

#[test]
fn include_paths_are_relative_to_the_ssh_folder() {
    let files = include_files("config.local", Path::new("/home/u/.ssh"), None);
    assert_eq!(files, [Path::new("/home/u/.ssh/config.local")]);
    let files = include_files("~/other/cfg", Path::new("/x"), Some(Path::new("/home/u")));
    assert_eq!(files, [Path::new("/home/u/other/cfg")]);
}

#[test]
fn include_globs_read_the_folder_in_order() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(dir.path().join("b.conf"), "").expect("write");
    std::fs::write(dir.path().join("a.conf"), "").expect("write");
    std::fs::write(dir.path().join("c.txt"), "").expect("write");
    let files = include_files("*.conf", dir.path(), None);
    let names: Vec<String> = files
        .iter()
        .map(|file| file.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["a.conf", "b.conf"]);
}

#[test]
fn safe_aliases() {
    assert!(is_safe_alias("box-staging.eu_1"));
    assert!(is_safe_alias("deploy@box"));
    assert!(!is_safe_alias("-oProxyCommand=x"));
    assert!(!is_safe_alias("a;rm"));
    assert!(!is_safe_alias(""));
}

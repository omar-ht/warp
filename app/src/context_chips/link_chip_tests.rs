use super::{LinkChipValue, is_link_chip, parse_link_chip_value, shown_text};
use crate::context_chips::ContextChipKind;

#[test]
fn parse_splits_the_url_and_the_text() {
    assert_eq!(
        parse_link_chip_value(
            "https://example.atlassian.net/browse/ABC-1\tABC-1 · In Progress · Fix login\n"
        ),
        LinkChipValue {
            url: Some("https://example.atlassian.net/browse/ABC-1"),
            text: "ABC-1 · In Progress · Fix login",
        }
    );
}

#[test]
fn parse_keeps_a_line_with_no_tab_as_text() {
    assert_eq!(
        parse_link_chip_value("ABC-1"),
        LinkChipValue {
            url: None,
            text: "ABC-1",
        }
    );
}

#[test]
fn parse_drops_a_url_that_is_not_https() {
    for url in [
        "http://example.com/x",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "",
    ] {
        let value = format!("{url}\tABC-1");
        assert_eq!(parse_link_chip_value(&value).url, None, "{url}");
        assert_eq!(parse_link_chip_value(&value).text, "ABC-1");
    }
}

#[test]
fn parse_drops_a_url_with_white_space() {
    assert_eq!(
        parse_link_chip_value("https://example.com/a b\tABC-1").url,
        None
    );
}

#[test]
fn shown_text_hides_the_url_of_a_link_chip_only() {
    let value = "https://example.atlassian.net/browse/ABC-1\tABC-1".to_owned();
    assert_eq!(
        shown_text(&ContextChipKind::JiraTicket, value.clone()),
        "ABC-1"
    );
    assert_eq!(shown_text(&ContextChipKind::Hostname, value.clone()), value);
}

#[test]
fn shown_text_hides_the_url_of_the_pull_request_chip() {
    let value = "https://github.com/acme/app/pull/42\tPR #42 · checks ✓".to_owned();
    assert_eq!(
        shown_text(&ContextChipKind::PullRequestStatus, value),
        "PR #42 · checks ✓"
    );
}

#[test]
fn shown_text_hides_the_url_of_the_aws_chip() {
    let value = "https://eu-central-1.console.aws.amazon.com/console/home?region=eu-central-1\t\
                 ⚠ prod · aws default · 123456789012 · eu-central-1"
        .to_owned();
    assert_eq!(
        shown_text(&ContextChipKind::AwsProfile, value),
        "⚠ prod · aws default · 123456789012 · eu-central-1"
    );
}

#[test]
fn the_github_account_chip_is_a_link_chip() {
    let value = "https://github.com/acme/app\t⚠ gh acme-dev · no git email".to_owned();
    assert!(is_link_chip(&ContextChipKind::GithubAccount));
    assert_eq!(
        shown_text(&ContextChipKind::GithubAccount, value),
        "⚠ gh acme-dev · no git email"
    );
}

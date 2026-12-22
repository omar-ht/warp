//! Link chips: prompt chips whose value comes from a small script, and whose click opens a URL.
//!
//! The script prints one line: an `https://` URL, a tab, and the text to show. For example:
//! `https://example.atlassian.net/browse/ABC-123<TAB>ABC-123 · In Progress · Fix the login page`.
//! The scripts are in `custom/prompt-chips/` in the repo root. They run only in local sessions,
//! because an SSH session runs the command on the remote host.

use std::time::Duration;

use warp_core::ui::icons::Icon;

use super::ContextChipKind;
use super::context_chip::{
    ChipRuntimePolicy, ContextChip, RefreshConfig, ShellCommand, ShellCommandGenerator,
};

/// The chip runs its script at this interval. The script keeps a cache, so most runs make no
/// network call.
const REFRESH_INTERVAL: Duration = Duration::from_secs(60);
/// A script that waits longer than this (for example on a slow network) gives no value.
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(8);
const JIRA_SCRIPT: &str = "warp-jira-chip";
const PULL_REQUEST_SCRIPT: &str = "warp-pr-chip";
const AWS_SCRIPT: &str = "warp-aws-chip";
const GITHUB_ACCOUNT_SCRIPT: &str = "warp-gh-account-chip";

/// A link chip value: the URL to open on a click, and the text to show.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LinkChipValue<'a> {
    /// `None` when the value has no URL, or when the URL does not start with `https://`.
    pub url: Option<&'a str>,
    pub text: &'a str,
}

/// Splits a script line into its URL and its text. A line with no tab is all text.
pub(crate) fn parse_link_chip_value(value: &str) -> LinkChipValue<'_> {
    let value = value.trim();
    let Some((url, text)) = value.split_once('\t') else {
        return LinkChipValue {
            url: None,
            text: value,
        };
    };
    let url = url.trim();
    let url = (url.starts_with("https://") && !url.contains(char::is_whitespace)).then_some(url);
    LinkChipValue {
        url,
        text: text.trim(),
    }
}

pub(crate) fn is_link_chip(kind: &ContextChipKind) -> bool {
    matches!(
        kind,
        ContextChipKind::JiraTicket
            | ContextChipKind::PullRequestStatus
            | ContextChipKind::AwsProfile
            | ContextChipKind::GithubAccount
    )
}

/// The text that the prompt shows for a chip value. A link chip shows its text, never its URL.
pub(crate) fn shown_text(kind: &ContextChipKind, value: String) -> String {
    if is_link_chip(kind) {
        parse_link_chip_value(&value).text.to_owned()
    } else {
        value
    }
}

/// The tooltip of a link chip.
pub(crate) fn tooltip(kind: &ContextChipKind) -> &'static str {
    match kind {
        ContextChipKind::JiraTicket => "Open the ticket in Jira",
        ContextChipKind::PullRequestStatus => "Open the pull request",
        ContextChipKind::AwsProfile => "Open the AWS console",
        ContextChipKind::GithubAccount => "Open the repo on GitHub",
        _ => "Open the link",
    }
}

pub(crate) fn icon(kind: &ContextChipKind) -> Icon {
    match kind {
        ContextChipKind::JiraTicket => Icon::TaskListBlock,
        ContextChipKind::PullRequestStatus => Icon::Github,
        ContextChipKind::AwsProfile => Icon::Aws,
        ContextChipKind::GithubAccount => Icon::User,
        _ => Icon::LinkExternal,
    }
}

/// The Jira ticket of the current git branch, from the `warp-jira-chip` script.
pub(crate) fn jira_ticket_chip() -> ContextChip {
    script_chip("Jira Ticket", JIRA_SCRIPT)
}

/// The pull request of the current git branch with its CI and review state, from the
/// `warp-pr-chip` script. The upstream `GithubPullRequest` chip shows only the number.
pub(crate) fn pull_request_status_chip() -> ContextChip {
    script_chip("Pull Request Status", PULL_REQUEST_SCRIPT)
}

/// The AWS profile, account and region of the session, from the `warp-aws-chip` script. The
/// shell sends `AWS_PROFILE` at each prompt, so the script sees it.
pub(crate) fn aws_profile_chip() -> ContextChip {
    script_chip("AWS Profile", AWS_SCRIPT)
}

/// The GitHub account of the repo remote, from the `warp-gh-account-chip` script.
pub(crate) fn github_account_chip() -> ContextChip {
    script_chip("GitHub Account", GITHUB_ACCOUNT_SCRIPT)
}

fn script_chip(title: &str, script: &str) -> ContextChip {
    ContextChip::shell_builtin_with_runtime_policy(
        title,
        ShellCommandGenerator::new(
            ShellCommand::portable(script),
            Some(vec![script.to_owned()]),
        ),
        None,
        RefreshConfig::Periodically {
            interval: REFRESH_INTERVAL,
        },
        // No fingerprint inputs: a fingerprint skips the periodic run while the branch stays
        // the same, and then a new ticket status never shows.
        ChipRuntimePolicy::new(
            [script.to_owned()],
            true, /* local_only */
            Some(SCRIPT_TIMEOUT),
            std::iter::empty(),
        ),
    )
}

#[cfg(test)]
#[path = "link_chip_tests.rs"]
mod tests;

# shellcheck shell=bash disable=SC2034
# Settings for the warp-gh-account-chip and warp-pr-chip scripts. Copy this
# file to ~/.config/warp-fork/github-accounts.sh and change the values.

# One GitHub account on each line: "<host> <GitHub user> <git email>".
# <host> is the host in the remote URL: github.com, or an SSH host alias from
# ~/.ssh/config when you use more than one account.
GITHUB_ACCOUNTS="
github-work  acme-dev   dev@acme.example
github-home  dev-home   dev@example.com
"

# Settings for morning-brief. Copy this file to ~/.config/morning-brief/config.sh
# and change the values. The script sources the file with bash.

# The folder for the briefs (one YYYY-MM-DD.md file for each day, and latest.md).
OUT_DIR="$HOME/.local/share/morning-brief"

# Folders with git repos. The script scans each repo directly below each folder.
REPO_ROOTS="$HOME/code"

# A git --author pattern (case-insensitive). Use a part of your name or email.
GIT_AUTHOR_PATTERN="you@example.com"

# Jira. Get the cloudId from the Atlassian connector (getAccessibleAtlassianResources).
JIRA_SITE="example.atlassian.net"
JIRA_CLOUD_ID="00000000-0000-0000-0000-000000000000"
JIRA_PROJECTS="ABC"

# Slack. Use channel IDs, not names. Format: "ID:name ID:name".
SLACK_USER_ID="U00000000"
SLACK_CHANNELS="C00000000:general"

# GitHub pull requests through the gh CLI (1 = on, 0 = off).
GH_ENABLED=1

# The Claude model and the time limit for one run.
CLAUDE_MODEL="sonnet"
CLAUDE_TIMEOUT_SECONDS=600

# More read-only tools, comma-separated. After you connect Google Calendar in
# claude.ai, add its read tools (the script always blocks its write tools):
# EXTRA_ALLOWED_TOOLS="mcp__claude_ai_Google_Calendar__list_events,mcp__claude_ai_Google_Calendar__get_event,mcp__claude_ai_Google_Calendar__list_calendars"
EXTRA_ALLOWED_TOOLS=""

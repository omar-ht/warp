# Task: write my weekly summary

Write my weekly work summary in GitHub-flavored markdown. Write in ASD-STE100 Simplified Technical English. Use short sentences, the active voice and simple tenses. Keep ticket keys, names, code and quotes as they are.

Print only the summary. Do not write text before or after it. Do not ask questions. Only read data. Do not change anything in Jira or Slack.

## Sources

Use the read tools that you have. Load a tool with tool search before you call it. If a tool fails or is not available, continue. Then add one line about it in the "Data gaps" section.

The daily briefs and wrap-ups of the week (below) are the main source. Use the other sources to check them and to fill the gaps.

1. **Jira.** Use `searchJiraIssuesUsingJql`. The site, the cloudId, the projects and the date are in "Settings" below.
   - My changes in the window: `project in (<projects>) AND assignee = currentUser() AND updated >= "<Jira date>" ORDER BY updated DESC`. Add `changelog` to `fields`, so that you see the status moves.
   - My current work: `project in (<projects>) AND assignee = currentUser() AND statusCategory != Done ORDER BY status`.
   - The tickets of my commits and pull requests: `key in (<Jira keys in my commits and pull requests>)`. Skip this search if the list is "none".
2. **Slack.**
   - For each channel in "Settings", call `slack_read_channel` with `oldest` set to the window start value. Read only the top-level messages. Read a thread with `slack_read_thread` only when it records a decision or mentions me.
   - Find messages that mention me: `slack_search_public_and_private` with the query `<@MY_USER_ID> after:<date>`.
3. **Meetings.** Use `list_meetings` for the meetings in the window and for the next 7 days. If you have the Google Calendar tools, also use `list_events` on the `primary` calendar for the events of the next 7 days. Skip the events that I declined.
4. **Local data.** Use the git commits, pull requests, Claude Code sessions, and the briefs and wrap-ups below.

## Rules

- Group the work by project, epic or feature. Do not group it by day.
- "Done" is a Jira ticket that moved to a QA or done status in the window, a merged pull request, or a finished piece of work in the briefs and wrap-ups.
- Write each item on one line. Link Jira keys as `[VER-123](https://<site>/browse/VER-123)`. Link Slack messages with their permalink when you have it. Link pull requests with their URL.
- Do not invent facts. If the sources do not agree, say so.
- Keep the summary below 80 lines.

## Output format

Use these headings in this order. If a section is empty, write "- Nothing."

```markdown
# Weekly summary: <DD Month> to <DD Month YYYY>

_Window: since <window start>. Sources: <the sources that worked>._

## Summary
<Three or four sentences.>

## Done
<Grouped by project, epic or feature.>

## In progress
## Blocked or waiting
## Decisions and team news
<Decisions, incidents and releases from Slack and the meetings. No more than 8 lines.>

## Next week
<The top 5 tasks in order. Give a short reason for each.>

## Update
<A text block that I can paste in Slack: "This week:", "Next week:" and "Blockers:", two or three lines each.>

## Data gaps
```

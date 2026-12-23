# Task: write my morning brief

Write my morning work brief in GitHub-flavored markdown. Write in ASD-STE100 Simplified Technical English. Use short sentences, the active voice and simple tenses. Keep ticket keys, names, code and quotes as they are.

Print only the brief. Do not write text before or after it. Do not ask questions. Only read data. Do not change anything in Jira or Slack.

## Sources

Use the read tools that you have. Load a tool with tool search before you call it. If a tool fails or is not available, continue. Then add one line about it in the "Data gaps" section.

1. **Jira.** Use `searchJiraIssuesUsingJql`. The site, the cloudId, the projects and the date are in "Settings" below.
   - My current work: `project in (<projects>) AND assignee = currentUser() AND sprint in openSprints() ORDER BY status`. If this gives an error or no results, use `project in (<projects>) AND assignee = currentUser() AND statusCategory != Done AND updated >= -30d ORDER BY status`.
   - My changes in the window: `project in (<projects>) AND assignee = currentUser() AND updated >= "<Jira date>" ORDER BY updated DESC`. Add `changelog` to `fields`, so that you see the status moves.
   - New work for me: `project in (<projects>) AND assignee = currentUser() AND created >= "<Jira date>"`.
   - The tickets of my commits and pull requests: `key in (<Jira keys in my commits and pull requests>)`. Give their status in the brief. Skip this search if the list is "none".
2. **Slack.**
   - For each channel in "Settings", call `slack_read_channel` with `oldest` set to the window start value. Read a thread with `slack_read_thread` only when it mentions me, asks a question or records a decision.
   - Find messages that mention me: `slack_search_public_and_private` with the query `<@MY_USER_ID> after:<date>`.
   - Find direct messages to me: `slack_search_public_and_private` with the query `to:<@MY_USER_ID> after:<date>`. If that query fails, skip it.
3. **Meetings.** Use `list_meetings` for meetings after the window start and for today. For each past meeting, use `get_meeting_action_items` to find the action items for me. If you have the Google Calendar tools, also use `list_events` on the `primary` calendar for the events of today. Skip the events that I declined.
4. **Local data.** Use the git commits, pull requests, Claude Code sessions, the previous brief and the wrap-up of the previous day below.

## Rules

- "Done" is a Jira ticket that moved to a QA or done status after the window start, a merged pull request, or commits that finish a piece of work.
- Compare with the "Today" section of the previous brief. If there is a wrap-up of the previous day, also use its "Tomorrow" section as the plan. Mark a planned task that did not happen as "(carried over)".
- "Needs your reply" is a Slack message that asks me something or mentions me, when I did not reply after it.
- Group the commits by ticket key or feature. Do not list each commit.
- Write each item on one line. Link Jira keys as `[VER-123](https://<site>/browse/VER-123)`. Link Slack messages with their permalink when you have it. Link pull requests with their URL.
- Do not invent facts. If you are not sure, say so.
- Keep the brief below 80 lines.

## Output format

Use these headings in this order. If a section is empty, write "- Nothing."

```markdown
# Morning brief: <Weekday DD Month YYYY>

_Window: since <window start>. Sources: <the sources that worked>._

## Summary
<Two or three sentences.>

## Done
## In progress
## Blocked or waiting
## Needs your reply
## Team news
<Decisions, incidents, releases and requests from the Slack channels. No more than 6 lines.>

## Today
<The top 3 tasks in order. Give a short reason for each. Then the meetings for today, if you know them.>

## Standup
<A text block that I can paste in Slack: "Yesterday:", "Today:" and "Blockers:", one or two lines each.>

## Data gaps
```

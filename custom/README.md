# Warp fork: install and use

This fork of the open-source [Warp](https://github.com/warpdotdev/warp) terminal adds tools for daily development work: a morning brief, prompt chips for Jira, pull requests, AWS and GitHub accounts, panels for Claude Code sessions, Git repos and SSH hosts, and some safety guards.

All fork code is in new files, mostly in this `custom/` folder and in new Rust modules. The edits to upstream files are small, so that upstream merges stay easy.

- Use the branch **`fork-main`**. It has all fork work.
- The steps below were tested on one Mac (Apple silicon, macOS 26). Tell the maintainer if a step fails on your Mac.

## 1. Install

### 1.1 What you need

| Tool | Why | Install |
|---|---|---|
| Xcode (the full app, not only the command line tools) | The macOS build | App Store. Then run `sudo xcode-select --switch /Applications/Xcode.app` and `xcodebuild -runFirstLaunch`. |
| Homebrew | The packages below | See <https://brew.sh> |
| Rust (rustup) | The build | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh` |
| `protoc` (protobuf) | The build | `brew install protobuf` |
| `cargo-bundle` 0.11.0 | Makes the `.app` | `./script/install_cargo_bundle` in the repo, after the clone (step 1.2) |
| `gh` (GitHub CLI) | The PR chip, the brief | `brew install gh`, then `gh auth login` |
| `claude` (Claude Code CLI) | The morning brief, the wrap-up, the weekly summary | See the Claude Code docs. Connect Jira and Slack in claude.ai. |
| `aws` CLI | The AWS chip (optional) | `brew install awscli` |
| `sqlite3` | The tab database copy | Comes with macOS |

### 1.2 Build the app

```sh
git clone https://github.com/omar-ht/warp.git warp-fork
cd warp-fork
git switch fork-main
./script/install_cargo_bundle
WARP_SKIP_COMMON_SKILLS_INSTALL=1 ./script/run --dont-open --format osx
open target/debug/bundle/osx/WarpOss.app
```

- Do not run `./script/bootstrap`, because it also installs Docker, gcloud and other tools that the fork does not need.
- The first build takes 30 to 60 minutes. A later build is faster.
- Quit WarpOss (Cmd+Q) before you build again, because `./script/run` deletes the old app first.
- Close other large apps during the build. A build with low memory uses swap and takes much longer.
- `--format osx` makes only the app. Without it, the build also makes a disk image with a second app copy in `bundle/dmg/`, and macOS then shows two WarpOss icons.
- Start the app from `target/debug/bundle/osx/`. If you have an old `target/debug/bundle/dmg/` folder, delete it.
- The app keeps its settings in `~/.warp-oss/`. Your normal Warp app is not changed.

### 1.3 Install the command-line tools

```sh
custom/install.sh                         # the tools and the settings files
custom/install.sh --with-db-backup        # also the daily tab database copy
custom/install.sh --with-terraform-guard  # also the prod guard for terraform
```

The script links the tools into `~/.local/bin` and copies each example settings file that you do not have yet. It never replaces your files. Make sure that `~/.local/bin` is in your `PATH`. To remove the tools, run `custom/install.sh --uninstall`.

### 1.4 Edit your settings

| File | For |
|---|---|
| `~/.config/morning-brief/config.sh` | The morning brief: Jira project, Slack channels, repo folders, git author |
| `~/.config/warp-fork/jira.sh` | The Jira chip: site and project keys |
| `~/.config/warp-fork/github-accounts.sh` | The GitHub account chip: your accounts (one line each: host alias, user, email) |
| `~/.config/warp-fork/prod-guard.sh` | The prod guard and the AWS chip: prod patterns, account names |
| `~/.config/warp-fork/git-roots` | The Git repos panel: your code folders, one on each line |

For the Jira chip title and status, save a Jira API token in the macOS keychain:

1. Open <https://id.atlassian.com/manage-profile/security/api-tokens> and click **Create API token**. Do not use the "with scopes" option, because a scoped token does not work with your site address.
2. Click **Copy** in the token dialog.
3. Run this command. It saves the token from the clipboard only when the clipboard holds a token:

```sh
[[ "$(pbpaste)" == ATATT* ]] && security add-generic-password -U -a "$(git config --global user.email)" -s warp-jira-chip -w "$(pbpaste)" && echo saved
```

Do not type or paste the token at a `security ... -w` prompt, because that prompt keeps only the first 128 characters. A Jira token is longer, so Jira refuses the cut token. The account (`-a`) must be the email of your Atlassian login.

### 1.5 First start

The fork opens straight to the terminal, with no onboarding and no login screen. You can sign in later from the app. To get the upstream start with the login screen back, create the file `~/.config/warp-fork/show-login`.

## 2. Fork features

Open the command palette with **Cmd+P** and type the command name.

| # | Feature | How to use it | Tested in the app |
|---|---|---|---|
| 1 | Meetings in the brief | Connect Google Calendar in claude.ai, then add its read tools to `EXTRA_ALLOWED_TOOLS` (see `custom/morning-brief/config.example.sh`) | Script tested |
| 2 | Copy the standup | Palette: "Copy the standup from the morning brief" | Yes |
| 3 | End-of-day wrap-up | Palette: "Write the end-of-day wrap-up" | No |
| 4 | Weekly summary | Palette: "Write the weekly summary" | No |
| 5 | Jira chip | Prompt chip "Jira Ticket" | Yes |
| 6 | PR chip | Prompt chip "Pull Request Status" | Yes |
| 7 | AWS chip and prod guard | Prompt chip "AWS Profile", and `terraform` in a prod folder | Yes |
| 8 | GitHub account chip | Prompt chip "GitHub Account" | Yes |
| 9 | Project layouts | `warp-layout <name>`, or Cmd+Ctrl+L | Yes (the open step) |
| 10 | Claude Code sessions | Palette: "Open Claude Code sessions" | Yes |
| 11 | Git repos panel | Palette: "Open Git repos panel" | Yes |
| 12 | Agent status dots | Vertical tabs and the Warp plugin for Claude Code | Upstream feature |
| 13 | Command runtime and alert | Built in: each block shows its runtime; a notification comes after a long command | Upstream feature |
| 14 | Paste guard | Automatic | Not yet |
| 15 | SSH hosts | Palette: "Open SSH hosts" | Not yet |
| 16 | Session archive | Automatic; `warp-archive search <text>` | Not yet |
| 17 | No login screen | Automatic | Not yet |
| 18 | Tab database copy | `warp-db-backup` (daily with `--with-db-backup`) | Script tested |
| 19 | Upstream sync | `warp-upstream-sync` (for the maintainer) | Script tested |

### 2.1 Morning brief, standup, wrap-up and weekly summary

The morning brief is a tab that shows what happened since your last workday: Jira tickets, Slack messages for you, your git work, your pull requests and your Claude Code sessions. It shows a plan for today and a standup text.

- Open it with **Cmd+Option+M**, or the palette command "Open morning brief". The first open of each day writes a new brief. The brief day starts at 05:00.
- "Write the morning brief again" writes it again now.
- "Copy the standup from the morning brief" puts the standup text on the clipboard. Paste it into Slack yourself. The tool never posts.
- "Write the end-of-day wrap-up" lists what you did today and gives the top 3 tasks for tomorrow.
- "Write the weekly summary" writes a summary of the week, for reports and 1:1s.
- The files are in `~/.local/share/morning-brief/`.

The brief runs `claude -p` with **read-only** tools for Jira, Slack and meetings. All write tools are blocked. A run costs Claude usage.

### 2.2 Prompt chips (items 5 to 8)

A prompt chip is a small label in the prompt. A click on a link chip opens its page.

| Chip | Shows | A click opens |
|---|---|---|
| Jira Ticket | The ticket key from the branch name (`ABC-123-fix-login`), its status and its title | The ticket |
| Pull Request Status | The PR of the branch, the CI state and the review state | The PR |
| AWS Profile | The AWS profile, the account and the region. "⚠ prod" in a prod folder or profile | The AWS console |
| GitHub Account | The GitHub account of the repo remote. "⚠" when your git email does not match | The repo |

To add a chip:

1. Right-click a chip in the prompt, then click **Edit prompt**. You can also use Cmd+P, then "Edit Prompt".
2. Drag the chip from the top area into the dashed box. The editor shows each chip as a sample value, for example `ABC-123 · In Progress · Fix the login page`.
3. Click **Save**.
4. Open a new tab. Only new tabs send the AWS profile to the chips.

A tab that runs Claude Code shows the agent toolbar instead of the prompt. It has its own chip list (the slider icon).

### 2.3 Prod guard (item 7)

With `--with-terraform-guard`, `~/.local/bin/terraform` is a guard in front of the real `terraform`. In a prod folder (a path with `/prod/` or `/production/`, a prod workspace or a prod var file), these commands ask you to type `prod` first: `apply`, `destroy`, `import`, `refresh`, `taint`, `untaint`, `force-unlock`, `state rm|mv|push|replace-provider` and `workspace delete`. Other commands run at once.

- Press Enter to stop. Type `prod` only when you are sure.
- With no terminal (for example a script or an AI agent), the guard stops the command.
- `bash -l` can put Homebrew first in `PATH`. Then the guard does not apply.

### 2.4 Project layouts (item 9)

A layout opens a fixed set of tabs, for example your API repo, your web repo and a logs tab.

```sh
warp-layout new work ~/code/api ~/code/web "~/code/api=aws logs tail /ecs/my-api --follow"
warp-layout work        # open it in a new window
warp-layout             # list the layouts
warp-layout edit work   # change it
```

`DIR=CMD` runs `CMD` in that tab. A layout is a Warp launch configuration in `~/.warp-oss/launch_configurations/`. You can also open it from the launch configuration palette (**Cmd+Ctrl+L**). See `custom/layouts/examples/project.yaml` for tab colors and split panes.

### 2.5 Claude Code sessions, Git repos and SSH hosts (items 10, 11, 15)

- **Claude Code sessions**: a tab that lists your Claude Code sessions for each project. A click runs `claude --resume <id>` in a new tab.
- **Git repos**: a tab that shows the branch, the changed files and the ahead/behind state of each repo in the folders of `~/.config/warp-fork/git-roots`. It does not fetch. A click opens the repo in a new tab.
- **SSH hosts**: a tab that lists the hosts of `~/.ssh/config` (and its `Include` files), with the target, the jump host and the port forwards. A click opens a new tab and runs `ssh <host>`. A host with forwards has a **Tunnel** button, which runs `ssh -N` (the forwards only, no shell). A GitHub alias only tests the key (`ssh -T`). Add each server as a `Host` block with `LocalForward` lines, and it shows in the list.

### 2.6 Agent status dots (item 12)

Turn on vertical tabs, then install the Warp plugin for Claude Code:

```
/plugin marketplace add warpdotdev/claude-code-warp
/plugin install warp@claude-code-warp
```

A tab then shows when a Claude Code run waits for you or is done.

### 2.7 Command runtime and alert (item 13)

This is an upstream feature. Each block shows how long its command took. A desktop notification comes when a long command ends and the window is not in front.

Turn on notifications in Settings > Features > Notifications. The long-command alert is on by default, with a limit of 30 seconds.

### 2.8 Paste guard (item 14)

When a program runs in a tab and it does not use bracketed paste (for example `cat`, an old REPL, or a command that reads input), each line break of a paste acts as Enter. Then a paste of more than one line can run commands at once.

The fork holds back such a paste and shows a message. Paste again within 8 seconds to send it. A paste into the Warp input box is not changed, because the input box only inserts the text. A modern shell, Claude Code and vim use bracketed paste, so they get the paste at once.

### 2.9 Session archive (item 16)

When you close a terminal tab, Warp deletes its saved commands and output. The fork first writes them to a text file in `~/.local/share/warp-fork/archive/<day>/`.

Warp keeps a closed tab for 60 seconds, so that Cmd+Shift+T can reopen it. The archive file comes after that time.

```sh
warp-archive                 # the newest closed tabs
warp-archive search "error"  # search all closed tabs (a regex, case is ignored)
warp-archive show 3          # show one closed tab
warp-archive off             # stop the archive (warp-archive on starts it again)
```

- Only you can read the folder. The app removes files older than 30 days.
- Warp saves the last 100 commands of a tab, and only when session restore is on. The archive has the same commands.
- The archive keeps terminal output, and output can contain secrets. Use `warp-archive off` if you do not want this.

### 2.10 Tab database copy (item 18)

The tab database (`warp.sqlite`) holds your windows, tabs and recent blocks. A bad build can damage it.

```sh
warp-db-backup               # make a copy now
warp-db-backup list          # list the copies (14 are kept)
warp-db-backup restore FILE  # put a copy back (quit Warp first)
warp-db-backup install       # make a copy each day, from the first Warp tab of the day
```

`install` adds a short hook to `~/.zshrc`. A launchd job cannot do this, because macOS does not let a background job read the data folder of the Warp app.

### 2.11 Upstream sync (item 19, for the maintainer)

```sh
warp-upstream-sync status      # how far fork-main is behind upstream
warp-upstream-sync             # merge upstream on a new branch and run cargo check
warp-upstream-sync --push      # also push the sync branch and the master mirror
warp-upstream-sync install     # run --push each Saturday at 10:00
```

The sync never changes your working tree. It merges in a new worktree on the branch `sync/upstream-YYYY-MM-DD`. A conflict or a failed build stops it, and nothing is pushed. The report is in `~/.local/share/warp-fork/upstream-sync/`.

## 3. Built-in Warp features

The fork keeps all features of upstream Warp. The terminal features below work with no account. The AI features and Warp Drive need a Warp account.

### 3.1 Shortcuts (macOS)

| Feature | Shortcut |
|---|---|
| Command palette (all commands, also the fork commands) | Cmd+P |
| Launch configuration palette (layouts) | Cmd+Ctrl+L |
| Tab configs menu | Cmd+Ctrl+T |
| Files palette | Cmd+O |
| Navigation palette (go to a tab or a pane) | Cmd+Shift+P |
| New tab | Cmd+T |
| Reopen a closed tab | Cmd+Shift+T |
| Split pane right / down | Cmd+D / Cmd+Shift+D |
| Previous / next pane | Cmd+[ / Cmd+] |
| Go to the pane in a direction | Cmd+Option+arrow |
| Close the pane | Cmd+W |
| Find in the terminal or in a selected block | Cmd+F |
| Clear the blocks | Cmd+K |
| Command search | Ctrl+R |
| Workflows | Ctrl+Shift+R |
| Project explorer | Ctrl+1 |
| Global search | Cmd+Shift+F |
| Vertical tabs panel (when vertical tabs are on) | Cmd+B |
| Settings | Cmd+, |
| Keyboard shortcuts page | Cmd+/ |
| Keybindings editor | Cmd+Ctrl+K |

You can change each shortcut in the keybindings editor. Some commands have no shortcut, for example "Rename tab" and the theme picker. Find them in the command palette.

### 3.2 Features that need a Warp account

- Agent Mode and the agent panes (Ctrl+Space), AI command suggestions (Ctrl+`) and the agent conversation list (Cmd+Shift+A).
- Cloud agent tabs.
- Warp Drive (Cmd+\\): shared workflows, notebooks and environment variables.
- Share a session or a block.

With no account, these features show a "Sign in" button. To sign in, click that button. You can also create the file `~/.config/warp-fork/show-login` to get the login screen at the start.

### 3.3 Settings and files

- **Settings file:** `~/.warp-oss/settings.toml`. Open it with the palette command "Open settings file". The app reads the file again when you save it.
- **Launch configurations:** `~/.warp-oss/launch_configurations/` (the fork layouts are also here).
- **Tab configs:** `~/.warp-oss/tab_configs/`. Open one with Cmd+Ctrl+T or with the "+" menu of a new tab.
- **Themes:** put your own themes in `~/.warp-oss/themes/`. Pick a theme with the palette command for the theme picker.
- **Session restore:** on by default. Warp opens your windows and tabs again after a restart. The setting is in Settings > Features > Session.
- **Notifications:** Settings > Features > Notifications. The alert for long commands is on by default, with a limit of 30 seconds.
- **Secret redaction:** off by default. Turn it on in Settings > Privacy > Secret redaction. Warp then hides secrets, such as keys and tokens, in the terminal output.

## 4. Update the fork

Quit WarpOss (Cmd+Q) first, because the build deletes the old app. Then run:

```sh
git switch fork-main
git pull
WARP_SKIP_COMMON_SKILLS_INSTALL=1 ./script/run --dont-open --format osx
custom/install.sh
open target/debug/bundle/osx/WarpOss.app
```

## 5. Problems

| Problem | Fix |
|---|---|
| A new chip shows nothing | Open a new tab. Check the settings file of the chip. Run the chip script in a terminal, for example `warp-pr-chip`. |
| The Jira chip shows only the key | Save the Jira token in the keychain from the clipboard (see 1.4). A token typed at the `-w` prompt is cut at 128 characters. |
| The build is very slow | Quit WarpOss and other large apps. Check that no old `rustc` process still runs: `pgrep -fl rustc`. |
| The app does not start after a build | Start it from `target/debug/bundle/osx/WarpOss.app`. |
| Tabs are lost after a bad build | Quit WarpOss, run `warp-db-backup list`, then `warp-db-backup restore <file>`. |
| The morning brief stays on "writing" | Read the log in `~/.local/share/morning-brief/`. Check that `claude` works in a terminal. |
| A paste of more than one line does not arrive | The paste guard held it back. Paste again within 8 seconds. |

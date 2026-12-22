//! The morning brief is a daily work summary that an external `morning-brief` script writes as a
//! markdown file (see `custom/morning-brief/` in the repo root). This singleton runs the script and
//! tells the morning brief panes what to show.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, anyhow};
use instant::Instant;
use warpui::r#async::Timer;
use warpui::keymap::EditableBinding;
use warpui::{AppContext, Entity, ModelContext, SingletonEntity, WindowId};

use crate::workspace::{PaneViewLocator, WorkspaceAction};

/// Overrides the path of the script.
const COMMAND_ENV_VAR: &str = "WARP_MORNING_BRIEF_COMMAND";
/// Relative entries are under the home folder. They go before the inherited `PATH`, because an
/// app started from Finder gets only the minimal launchd `PATH`.
const EXTRA_PATH_DIRS: &[&str] = &[".local/bin", "/opt/homebrew/bin", "/usr/local/bin"];
/// Focus events are frequent, and each check starts a process.
const CHECK_INTERVAL: Duration = Duration::from_secs(60);
/// The script exits with this code when another run holds its lock.
const BUSY_EXIT_CODE: i32 = 2;
const BUSY_RETRY_DELAY: Duration = Duration::from_secs(20);
const BUSY_TEXT: &str = "Another morning-brief run is busy. Try again in one minute.";

/// A report that the `morning-brief` script writes only when the user asks for it. Each request
/// writes the report again. The report opens in a markdown file tab, not in the brief pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    /// The end-of-day wrap-up (`--wrapup`).
    WrapUp,
    /// The summary of the last 7 days (`--week`).
    Week,
}

impl ReportKind {
    /// The name of the report in toasts.
    pub fn name(self) -> &'static str {
        match self {
            ReportKind::WrapUp => "end-of-day wrap-up",
            ReportKind::Week => "weekly summary",
        }
    }

    /// The object ID of the toasts for this report. A new toast replaces an older one.
    pub fn toast_id(self) -> &'static str {
        match self {
            ReportKind::WrapUp => "morning_brief:wrapup",
            ReportKind::Week => "morning_brief:week",
        }
    }

    fn script_args(self) -> &'static [&'static str] {
        match self {
            ReportKind::WrapUp => &["--wrapup"],
            ReportKind::Week => &["--week"],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MorningBriefState {
    Idle,
    Writing,
    /// `revision` changes each time that the panes must load the file again.
    Ready {
        path: PathBuf,
        revision: u64,
    },
    Failed {
        message: String,
    },
}

pub enum MorningBriefEvent {
    StateChanged,
}

pub struct MorningBriefModel {
    state: MorningBriefState,
    running: bool,
    /// A forced run that arrived while another run was busy. It starts when that run ends.
    pending_force: bool,
    /// The brief that the last write failed to make. Focus does not try it again, because each
    /// try is a paid Claude call. A forced run clears it.
    failed_path: Option<PathBuf>,
    last_check: Option<Instant>,
    revision: u64,
    panes: HashMap<WindowId, PaneViewLocator>,
}

impl Default for MorningBriefModel {
    fn default() -> Self {
        Self {
            state: MorningBriefState::Idle,
            running: false,
            pending_force: false,
            failed_path: None,
            last_check: None,
            revision: 0,
            panes: HashMap::new(),
        }
    }
}

impl MorningBriefModel {
    pub fn state(&self) -> &MorningBriefState {
        &self.state
    }

    pub fn find_pane(&self, window_id: WindowId) -> Option<PaneViewLocator> {
        self.panes.get(&window_id).copied()
    }

    pub fn register_pane(&mut self, window_id: WindowId, locator: PaneViewLocator) {
        self.panes.insert(window_id, locator);
    }

    pub fn deregister_pane(&mut self, window_id: &WindowId) {
        self.panes.remove(window_id);
    }

    /// Makes sure that the brief for the current brief day exists, and writes it if it does not.
    /// With `force`, the script writes the brief again. Only one run happens at a time.
    pub fn check(&mut self, force: bool, ctx: &mut ModelContext<Self>) {
        if self.running {
            self.pending_force |= force;
            return;
        }
        if !force
            && self
                .last_check
                .is_some_and(|last_check| last_check.elapsed() < CHECK_INTERVAL)
        {
            return;
        }
        if force {
            self.failed_path = None;
        }
        self.running = true;
        self.last_check = Some(Instant::now());
        ctx.spawn(run_script(&["--path"]), move |me, result, ctx| {
            me.handle_path_result(result, force, ctx)
        });
    }

    fn handle_path_result(
        &mut self,
        result: Result<ScriptOutput>,
        force: bool,
        ctx: &mut ModelContext<Self>,
    ) {
        let path = match result.and_then(ScriptOutput::into_path) {
            Ok(path) => path,
            Err(err) => {
                self.fail(format!("{err:#}"), ctx);
                self.finish_run(ctx);
                return;
            }
        };
        if !force && path.is_file() {
            self.show(path, false, ctx);
            self.finish_run(ctx);
            return;
        }
        if !force && self.failed_path.as_ref() == Some(&path) {
            self.finish_run(ctx);
            return;
        }
        self.set_state(MorningBriefState::Writing, ctx);
        let args: &'static [&'static str] = if force { &["--force"] } else { &[] };
        ctx.spawn(run_script(args), move |me, result, ctx| {
            me.handle_write_result(result, path, ctx)
        });
    }

    fn handle_write_result(
        &mut self,
        result: Result<ScriptOutput>,
        expected_path: PathBuf,
        ctx: &mut ModelContext<Self>,
    ) {
        match result {
            Ok(output) if output.code == Some(BUSY_EXIT_CODE) => {
                // Another run (for example from a terminal) writes the brief. Look again later.
                self.last_check = None;
                ctx.spawn(Timer::after(BUSY_RETRY_DELAY), |me, _, ctx| {
                    me.check(false, ctx)
                });
            }
            Ok(output) => match output.into_path() {
                Ok(path) => {
                    self.failed_path = None;
                    self.show(path, true, ctx);
                }
                Err(err) => {
                    self.failed_path = Some(expected_path);
                    self.fail(format!("{err:#}"), ctx);
                }
            },
            Err(err) => {
                self.failed_path = Some(expected_path);
                self.fail(format!("{err:#}"), ctx);
            }
        }
        self.finish_run(ctx);
    }

    fn finish_run(&mut self, ctx: &mut ModelContext<Self>) {
        self.running = false;
        if std::mem::take(&mut self.pending_force) {
            self.check(true, ctx);
        }
    }

    fn fail(&mut self, message: String, ctx: &mut ModelContext<Self>) {
        self.set_state(MorningBriefState::Failed { message }, ctx);
    }

    fn show(&mut self, path: PathBuf, written: bool, ctx: &mut ModelContext<Self>) {
        let already_shown =
            matches!(&self.state, MorningBriefState::Ready { path: shown, .. } if *shown == path);
        if already_shown && !written {
            return;
        }
        self.revision += 1;
        let revision = self.revision;
        self.set_state(MorningBriefState::Ready { path, revision }, ctx);
    }

    fn set_state(&mut self, state: MorningBriefState, ctx: &mut ModelContext<Self>) {
        if self.state != state {
            self.state = state;
            ctx.emit(MorningBriefEvent::StateChanged);
        }
    }
}

impl Entity for MorningBriefModel {
    type Event = MorningBriefEvent;
}

impl SingletonEntity for MorningBriefModel {}

pub fn init(app: &mut AppContext) {
    app.register_editable_bindings([
        EditableBinding::new(
            "workspace:open_morning_brief",
            "Open morning brief",
            WorkspaceAction::OpenMorningBrief,
        )
        .with_key_binding("cmdorctrl-alt-m"),
        EditableBinding::new(
            "workspace:refresh_morning_brief",
            "Write the morning brief again",
            WorkspaceAction::RefreshMorningBrief,
        ),
        EditableBinding::new(
            "workspace:copy_morning_standup",
            "Copy the standup from the morning brief",
            WorkspaceAction::CopyMorningStandup,
        ),
        EditableBinding::new(
            "workspace:write_wrapup",
            "Write the end-of-day wrap-up",
            WorkspaceAction::WriteMorningReport(ReportKind::WrapUp),
        ),
        EditableBinding::new(
            "workspace:write_week_summary",
            "Write the weekly summary",
            WorkspaceAction::WriteMorningReport(ReportKind::Week),
        ),
    ]);
}

struct ScriptOutput {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl ScriptOutput {
    /// The script prints the path of the brief as the last line of its output.
    fn into_path(self) -> Result<PathBuf> {
        if self.code != Some(0) {
            return Err(anyhow!(self.error_text()));
        }
        self.stdout
            .lines()
            .rev()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| anyhow!("The morning-brief command printed no path."))
    }

    /// The path of a report that the script wrote. Another run holds the lock on exit code 2.
    fn into_report_path(self) -> Result<PathBuf> {
        if self.code == Some(BUSY_EXIT_CODE) {
            return Err(anyhow!(BUSY_TEXT));
        }
        self.into_path()
    }

    /// The text that the script printed, for example the Standup block of `--standup`.
    fn into_text(self) -> Result<String> {
        if self.code != Some(0) {
            return Err(anyhow!(self.error_text()));
        }
        let text = self.stdout.trim();
        if text.is_empty() {
            return Err(anyhow!("The morning-brief command printed no text."));
        }
        Ok(text.to_owned())
    }

    fn error_text(&self) -> String {
        let stderr = self.stderr.trim();
        if stderr.is_empty() {
            format!(
                "The morning-brief command exited with code {:?}.",
                self.code
            )
        } else {
            stderr.to_owned()
        }
    }
}

/// Gets the Standup block of today's brief from `morning-brief --standup`. The script reads the
/// brief file, so the app and the terminal give the same text. It never writes a brief.
pub async fn todays_standup() -> Result<String> {
    run_script(&["--standup"]).await?.into_text()
}

/// Writes the report again with the script, and returns its path. A run takes about one minute
/// and is a paid Claude call, so only an explicit user command starts it.
pub async fn write_report(kind: ReportKind) -> Result<PathBuf> {
    run_script(kind.script_args()).await?.into_report_path()
}

async fn run_script(args: &'static [&'static str]) -> Result<ScriptOutput> {
    #[cfg(not(feature = "local_fs"))]
    {
        let _ = args;
        Err(anyhow!("The morning brief needs a local file system."))
    }
    #[cfg(feature = "local_fs")]
    {
        use anyhow::Context as _;
        use command::Stdio;
        use command::r#async::Command;

        let home = dirs::home_dir().ok_or_else(|| anyhow!("The home folder is not known."))?;
        let program = std::env::var_os(COMMAND_ENV_VAR)
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/bin/morning-brief"));
        let mut path_dirs: Vec<PathBuf> =
            EXTRA_PATH_DIRS.iter().map(|dir| home.join(dir)).collect();
        if let Some(inherited) = std::env::var_os("PATH") {
            path_dirs.extend(std::env::split_paths(&inherited));
        }

        // No `kill_on_drop`: SIGKILL skips the script's cleanup trap and leaves its lock behind.
        let output = Command::new(&program)
            .args(args)
            .env("PATH", std::env::join_paths(path_dirs)?)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .with_context(|| format!("Could not run {}", program.display()))?;
        Ok(ScriptOutput {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

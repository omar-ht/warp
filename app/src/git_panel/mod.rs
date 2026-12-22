//! The Git panel lists the git repos under the user's code folders, with their branch, changed
//! files, sync state and last commit. The folders come from a roots file in the home folder.

pub mod scan;
pub mod view;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use instant::Instant;
use warpui::keymap::EditableBinding;
use warpui::{AppContext, Entity, ModelContext, SingletonEntity, WindowId};

use self::scan::StatusSummary;
use crate::workspace::{PaneViewLocator, WorkspaceAction};

/// The roots file, relative to the home folder. It is outside the Warp settings, so that it stays
/// the same for all Warp channels.
pub const ROOTS_FILE: &str = ".config/warp-fork/git-roots";
/// Focus events are frequent, and a refresh runs two `git` commands for each repo.
const RESCAN_INTERVAL: Duration = Duration::from_secs(30);
#[cfg(not(target_family = "wasm"))]
const PARALLEL_GIT_CALLS: usize = 6;
#[cfg(not(target_family = "wasm"))]
const GIT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoRow {
    pub path: PathBuf,
    pub name: String,
    /// `None` when `git status` failed or did not answer in time.
    pub status: Option<StatusSummary>,
    pub last_commit: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelState {
    Loading,
    /// The roots file is missing or lists no folder.
    NoRoots {
        roots_file: PathBuf,
    },
    Ready(Vec<RepoRow>),
}

pub enum GitPanelEvent {
    Changed,
}

pub struct GitPanelModel {
    state: PanelState,
    scanning: bool,
    last_scan: Option<Instant>,
    panes: HashMap<WindowId, PaneViewLocator>,
}

impl Default for GitPanelModel {
    fn default() -> Self {
        Self {
            state: PanelState::Loading,
            scanning: false,
            last_scan: None,
            panes: HashMap::new(),
        }
    }
}

impl GitPanelModel {
    pub fn state(&self) -> &PanelState {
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

    /// Reads the repos again in the background. Without `force`, a refresh starts only when the
    /// last one is older than [`RESCAN_INTERVAL`].
    pub fn refresh(&mut self, force: bool, ctx: &mut ModelContext<Self>) {
        if self.scanning {
            return;
        }
        if !force
            && self
                .last_scan
                .is_some_and(|last_scan| last_scan.elapsed() < RESCAN_INTERVAL)
        {
            return;
        }
        self.scanning = true;
        self.last_scan = Some(Instant::now());
        ctx.spawn(load_panel(), |me, state, ctx| {
            me.scanning = false;
            if state != me.state {
                me.state = state;
                ctx.emit(GitPanelEvent::Changed);
            }
        });
    }
}

impl Entity for GitPanelModel {
    type Event = GitPanelEvent;
}

impl SingletonEntity for GitPanelModel {}

#[cfg(not(target_family = "wasm"))]
async fn load_panel() -> PanelState {
    use futures::StreamExt;

    let Some(home) = dirs::home_dir() else {
        return PanelState::NoRoots {
            roots_file: PathBuf::from("~").join(ROOTS_FILE),
        };
    };
    let roots_file = home.join(ROOTS_FILE);
    // The walk does blocking file reads, so it runs on the blocking thread pool.
    let found = tokio::task::spawn_blocking({
        let roots_file = roots_file.clone();
        move || {
            let text = std::fs::read_to_string(&roots_file).ok()?;
            let roots = scan::parse_roots(&text, Some(&home));
            (!roots.is_empty()).then(|| scan::find_repos(&roots))
        }
    })
    .await
    .ok()
    .flatten();
    let Some(found) = found else {
        return PanelState::NoRoots { roots_file };
    };
    let mut rows: Vec<RepoRow> = futures::stream::iter(found)
        .map(load_repo)
        .buffer_unordered(PARALLEL_GIT_CALLS)
        .collect()
        .await;
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    PanelState::Ready(rows)
}

#[cfg(target_family = "wasm")]
async fn load_panel() -> PanelState {
    PanelState::Ready(Vec::new())
}

#[cfg(not(target_family = "wasm"))]
async fn load_repo(repo: scan::FoundRepo) -> RepoRow {
    use warp_util::git::run_git_command;

    let status = with_timeout(run_git_command(
        &repo.path,
        &["status", "--porcelain=v2", "--branch", "-z"],
    ))
    .await
    .ok()
    .map(|output| scan::parse_status(&output));
    let last_commit = with_timeout(run_git_command(&repo.path, &["log", "-1", "--format=%ct"]))
        .await
        .ok()
        .and_then(|output| output.trim().parse::<u64>().ok())
        .map(|seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
    RepoRow {
        path: repo.path,
        name: repo.name,
        status,
        last_commit,
    }
}

/// Stops waiting for a `git` command after [`GIT_TIMEOUT`]. The dropped command is killed, which
/// is safe for the read-only commands of the panel.
#[cfg(not(target_family = "wasm"))]
async fn with_timeout<T>(
    future: impl std::future::Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<T> {
    use futures::future::{Either, select};

    let future = std::pin::pin!(future);
    let timer = std::pin::pin!(warpui::r#async::Timer::after(GIT_TIMEOUT));
    match select(future, timer).await {
        Either::Left((result, _)) => result,
        Either::Right(_) => Err(anyhow::anyhow!("git did not answer in time")),
    }
}

pub fn init(app: &mut AppContext) {
    app.register_editable_bindings([EditableBinding::new(
        "workspace:open_git_panel",
        "Open Git repos panel",
        WorkspaceAction::OpenGitPanel,
    )]);
}

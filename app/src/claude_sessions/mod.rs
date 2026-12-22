//! Lists the user's Claude Code sessions by folder, so that a pane can show them and resume one in
//! a new terminal tab.

pub mod scan;
pub mod view;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use instant::Instant;
use warpui::keymap::EditableBinding;
use warpui::{AppContext, Entity, ModelContext, WindowId};

use self::scan::{ProjectGroup, SessionCache};
use crate::workspace::{PaneViewLocator, WorkspaceAction};

/// Focus events are frequent. A scan reads only changed files, but it still lists all folders.
const RESCAN_INTERVAL: Duration = Duration::from_secs(30);

pub enum ClaudeSessionsEvent {
    Changed,
}

#[derive(Default)]
pub struct ClaudeSessionsModel {
    groups: Vec<ProjectGroup>,
    /// Empty while a scan runs, because the scan owns it.
    cache: SessionCache,
    scanning: bool,
    /// False until the first scan ends, so that the pane can tell "loading" from "no sessions".
    loaded: bool,
    last_scan: Option<Instant>,
    panes: HashMap<WindowId, PaneViewLocator>,
}

impl ClaudeSessionsModel {
    pub fn groups(&self) -> &[ProjectGroup] {
        &self.groups
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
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

    /// Reads the session files again in the background. Without `force`, a scan starts only when
    /// the last one is older than [`RESCAN_INTERVAL`].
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
        let Some(projects_dir) = dirs::home_dir().map(|home| home.join(".claude/projects")) else {
            self.loaded = true;
            ctx.emit(ClaudeSessionsEvent::Changed);
            return;
        };
        self.scanning = true;
        self.last_scan = Some(Instant::now());
        let cache = std::mem::take(&mut self.cache);
        ctx.spawn(
            scan_in_background(projects_dir, cache),
            |me, result, ctx| {
                me.scanning = false;
                let was_loaded = std::mem::replace(&mut me.loaded, true);
                match result {
                    Ok((groups, cache)) => {
                        me.cache = cache;
                        if groups != me.groups || !was_loaded {
                            me.groups = groups;
                            ctx.emit(ClaudeSessionsEvent::Changed);
                        }
                    }
                    Err(err) => {
                        log::warn!("Could not read the Claude Code sessions: {err:#}");
                        if !was_loaded {
                            ctx.emit(ClaudeSessionsEvent::Changed);
                        }
                    }
                }
            },
        );
    }
}

impl Entity for ClaudeSessionsModel {
    type Event = ClaudeSessionsEvent;
}

impl warpui::SingletonEntity for ClaudeSessionsModel {}

/// The scan does blocking file reads, so it runs on the blocking thread pool and not on the
/// shared executor threads.
#[cfg(not(target_family = "wasm"))]
async fn scan_in_background(
    projects_dir: PathBuf,
    cache: SessionCache,
) -> Result<(Vec<ProjectGroup>, SessionCache)> {
    let result = tokio::task::spawn_blocking(move || {
        let (sessions, cache) = scan::scan(&projects_dir, cache);
        let groups = scan::group_by_folder(sessions, |cwd| cwd.is_dir());
        (groups, cache)
    })
    .await?;
    Ok(result)
}

#[cfg(target_family = "wasm")]
async fn scan_in_background(
    _projects_dir: PathBuf,
    _cache: SessionCache,
) -> Result<(Vec<ProjectGroup>, SessionCache)> {
    Ok((Vec::new(), SessionCache::new()))
}

pub fn init(app: &mut AppContext) {
    app.register_editable_bindings([EditableBinding::new(
        "workspace:open_claude_sessions",
        "Open Claude Code sessions",
        WorkspaceAction::OpenClaudeSessions,
    )]);
}

//! The SSH hosts panel lists the hosts of `~/.ssh/config`, with their target, jump host and port
//! forwards. A click opens a new tab and connects. A host with forwards also has a "Tunnel"
//! button, which opens the forwards with no remote shell (`ssh -N`).

pub mod parse;
pub mod view;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use instant::Instant;
use warpui::keymap::EditableBinding;
use warpui::{AppContext, Entity, ModelContext, SingletonEntity, WindowId};

use self::parse::SshHost;
use crate::workspace::{PaneViewLocator, WorkspaceAction};

/// The config file, relative to the home folder.
pub const CONFIG_FILE: &str = ".ssh/config";
/// A focus reads the config again when the last read is older than this.
const REREAD_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelState {
    Loading,
    /// The config file is missing or cannot be read.
    NoConfig {
        config_file: PathBuf,
    },
    Ready(Vec<SshHost>),
}

pub enum SshPanelEvent {
    Changed,
}

pub struct SshPanelModel {
    state: PanelState,
    reading: bool,
    last_read: Option<Instant>,
    panes: HashMap<WindowId, PaneViewLocator>,
}

impl Default for SshPanelModel {
    fn default() -> Self {
        Self {
            state: PanelState::Loading,
            reading: false,
            last_read: None,
            panes: HashMap::new(),
        }
    }
}

impl SshPanelModel {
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

    /// Reads the config again in the background. Without `force`, a read starts only when the
    /// last one is older than [`REREAD_INTERVAL`].
    pub fn refresh(&mut self, force: bool, ctx: &mut ModelContext<Self>) {
        if self.reading {
            return;
        }
        if !force
            && self
                .last_read
                .is_some_and(|last_read| last_read.elapsed() < REREAD_INTERVAL)
        {
            return;
        }
        self.reading = true;
        self.last_read = Some(Instant::now());
        ctx.spawn(load_hosts(), |me, state, ctx| {
            me.reading = false;
            if state != me.state {
                me.state = state;
                ctx.emit(SshPanelEvent::Changed);
            }
        });
    }
}

impl Entity for SshPanelModel {
    type Event = SshPanelEvent;
}

impl SingletonEntity for SshPanelModel {}

#[cfg(not(target_family = "wasm"))]
async fn load_hosts() -> PanelState {
    let Some(home) = dirs::home_dir() else {
        return PanelState::NoConfig {
            config_file: PathBuf::from("~").join(CONFIG_FILE),
        };
    };
    let config_file = home.join(CONFIG_FILE);
    let hosts = tokio::task::spawn_blocking({
        let config_file = config_file.clone();
        move || parse::read_hosts(&config_file, Some(&home))
    })
    .await
    .ok()
    .flatten();
    match hosts {
        Some(hosts) => PanelState::Ready(hosts),
        None => PanelState::NoConfig { config_file },
    }
}

#[cfg(target_family = "wasm")]
async fn load_hosts() -> PanelState {
    PanelState::Ready(Vec::new())
}

/// The command that a click runs. Returns `None` for an alias that is not safe in a shell.
pub fn connect_command(host: &SshHost, tunnel_only: bool) -> Option<String> {
    if !parse::is_safe_alias(&host.alias) {
        return None;
    }
    let alias = &host.alias;
    Some(if tunnel_only {
        format!("ssh -N -o ExitOnForwardFailure=yes {alias}")
    } else if host.is_git_only() {
        format!("ssh -T {alias}")
    } else {
        format!("ssh {alias}")
    })
}

pub fn init(app: &mut AppContext) {
    app.register_editable_bindings([EditableBinding::new(
        "workspace:open_ssh_panel",
        "Open SSH hosts",
        WorkspaceAction::OpenSshPanel,
    )]);
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

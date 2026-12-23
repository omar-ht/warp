//! Opens the SSH hosts panel, and runs an `ssh` command from it in a new terminal tab.

use std::collections::HashMap;
use std::sync::Arc;

use warpui::{SingletonEntity, ViewContext};

use super::Workspace;
use crate::app_state::{LeafContents, LeafSnapshot, PaneNodeSnapshot};
use crate::pane_group::{NewTerminalOptions, PanesLayout};
use crate::ssh_panel::SshPanelModel;

impl Workspace {
    /// Focuses the SSH hosts panel of this window, or opens it in a new tab.
    pub(super) fn open_ssh_panel(&mut self, ctx: &mut ViewContext<Self>) {
        if let Some(locator) = SshPanelModel::as_ref(ctx).find_pane(ctx.window_id()) {
            self.focus_pane(locator, ctx);
            return;
        }
        let panes_layout = PanesLayout::Snapshot(Box::new(PaneNodeSnapshot::Leaf(LeafSnapshot {
            is_focused: true,
            custom_vertical_tabs_title: None,
            contents: LeafContents::SshPanel,
        })));
        self.add_tab_with_pane_layout(panes_layout, Arc::new(HashMap::new()), None, ctx);
    }

    /// Opens a terminal tab in the home folder and runs the `ssh` command there. The command
    /// waits until the shell is ready.
    pub(super) fn run_ssh_command(&mut self, command: &str, ctx: &mut ViewContext<Self>) {
        // The panel makes only `ssh` commands with a checked alias.
        if !command.starts_with("ssh ") {
            log::warn!("Refused to run a command from the SSH hosts panel");
            return;
        }
        let mut options = NewTerminalOptions::default().with_homepage_hidden();
        if let Some(home) = dirs::home_dir() {
            options = options.with_initial_directory(home);
        }
        self.add_tab_with_pane_layout(
            PanesLayout::SingleTerminal(Box::new(options)),
            Arc::new(HashMap::new()),
            None,
            ctx,
        );
        self.active_tab_pane_group().update(ctx, |tab, ctx| {
            if let Some(terminal) = tab.active_session_view(ctx) {
                terminal.update(ctx, |terminal, ctx| {
                    terminal.execute_command_or_set_pending(command, ctx);
                });
            }
        });
    }
}

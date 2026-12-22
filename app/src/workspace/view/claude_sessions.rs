//! Opens the Claude Code sessions pane, and resumes a session in a new terminal tab.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use uuid::Uuid;
use warpui::{SingletonEntity, ViewContext};

use super::Workspace;
use crate::app_state::{LeafContents, LeafSnapshot, PaneNodeSnapshot};
use crate::claude_sessions::ClaudeSessionsModel;
use crate::pane_group::{NewTerminalOptions, PanesLayout};

impl Workspace {
    /// Focuses the Claude sessions pane of this window, or opens it in a new tab.
    pub(super) fn open_claude_sessions(&mut self, ctx: &mut ViewContext<Self>) {
        if let Some(locator) = ClaudeSessionsModel::as_ref(ctx).find_pane(ctx.window_id()) {
            self.focus_pane(locator, ctx);
            return;
        }
        let panes_layout = PanesLayout::Snapshot(Box::new(PaneNodeSnapshot::Leaf(LeafSnapshot {
            is_focused: true,
            custom_vertical_tabs_title: None,
            contents: LeafContents::ClaudeSessions,
        })));
        self.add_tab_with_pane_layout(panes_layout, Arc::new(HashMap::new()), None, ctx);
    }

    /// Opens a terminal tab in `cwd` and runs `claude --resume` there. The command waits until the
    /// shell is ready.
    pub(super) fn resume_claude_session(
        &mut self,
        cwd: PathBuf,
        session_id: &str,
        ctx: &mut ViewContext<Self>,
    ) {
        // The id goes into a shell command, so it must be a plain UUID.
        if Uuid::parse_str(session_id).is_err() {
            log::warn!("Refused to resume a Claude Code session with a bad id");
            return;
        }
        let options = NewTerminalOptions::default()
            .with_initial_directory(cwd)
            .with_homepage_hidden();
        self.add_tab_with_pane_layout(
            PanesLayout::SingleTerminal(Box::new(options)),
            Arc::new(HashMap::new()),
            None,
            ctx,
        );
        let command = format!("claude --resume {session_id}");
        self.active_tab_pane_group().update(ctx, |tab, ctx| {
            if let Some(terminal) = tab.active_session_view(ctx) {
                terminal.update(ctx, |terminal, ctx| {
                    terminal.execute_command_or_set_pending(&command, ctx);
                });
            }
        });
    }
}

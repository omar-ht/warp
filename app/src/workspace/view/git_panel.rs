//! Opens the Git panel.

use std::collections::HashMap;
use std::sync::Arc;

use warpui::{SingletonEntity, ViewContext};

use super::Workspace;
use crate::app_state::{LeafContents, LeafSnapshot, PaneNodeSnapshot};
use crate::git_panel::GitPanelModel;
use crate::pane_group::PanesLayout;

impl Workspace {
    /// Focuses the Git panel of this window, or opens it in a new tab.
    pub(super) fn open_git_panel(&mut self, ctx: &mut ViewContext<Self>) {
        if let Some(locator) = GitPanelModel::as_ref(ctx).find_pane(ctx.window_id()) {
            self.focus_pane(locator, ctx);
            return;
        }
        let panes_layout = PanesLayout::Snapshot(Box::new(PaneNodeSnapshot::Leaf(LeafSnapshot {
            is_focused: true,
            custom_vertical_tabs_title: None,
            contents: LeafContents::GitPanel,
        })));
        self.add_tab_with_pane_layout(panes_layout, Arc::new(HashMap::new()), None, ctx);
    }
}

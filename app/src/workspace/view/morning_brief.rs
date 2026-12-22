//! Opens the morning brief pane, and copies the Standup block of today's brief.

use std::collections::HashMap;
use std::sync::Arc;

use warpui::clipboard::ClipboardContent;
use warpui::{SingletonEntity, ViewContext};

use super::Workspace;
use crate::app_state::{LeafContents, LeafSnapshot, PaneNodeSnapshot};
use crate::morning_brief::{self, MorningBriefModel};
use crate::pane_group::PanesLayout;
use crate::view_components::DismissibleToast;

impl Workspace {
    /// Focuses the morning brief pane of this window, or opens it in a new tab.
    pub(super) fn open_morning_brief(&mut self, ctx: &mut ViewContext<Self>) {
        if let Some(locator) = MorningBriefModel::as_ref(ctx).find_pane(ctx.window_id()) {
            self.focus_pane(locator, ctx);
            return;
        }
        let panes_layout = PanesLayout::Snapshot(Box::new(PaneNodeSnapshot::Leaf(LeafSnapshot {
            is_focused: true,
            custom_vertical_tabs_title: None,
            contents: LeafContents::MorningBrief,
        })));
        self.add_tab_with_pane_layout(panes_layout, Arc::new(HashMap::new()), None, ctx);
    }

    /// Copies the Standup block of today's brief to the clipboard, and shows a toast with the
    /// result. The text is only copied: the user pastes it in Slack.
    pub(super) fn copy_morning_standup(&mut self, ctx: &mut ViewContext<Self>) {
        ctx.spawn(morning_brief::todays_standup(), |me, result, ctx| {
            let toast = match result {
                Ok(text) => {
                    ctx.clipboard().write(ClipboardContent::plain_text(text));
                    DismissibleToast::success("Standup copied. Paste it in Slack.".to_owned())
                }
                Err(err) => DismissibleToast::error(format!("Could not copy the standup: {err:#}")),
            };
            me.toast_stack.update(ctx, |toast_stack, ctx| {
                toast_stack.add_ephemeral_toast(toast, ctx);
            });
        });
    }
}

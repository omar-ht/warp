//! Opens the morning brief pane, copies the Standup block of today's brief, and writes and opens
//! the reports that the user asks for (for example the end-of-day wrap-up).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use warpui::clipboard::ClipboardContent;
use warpui::{SingletonEntity, ViewContext};

use super::Workspace;
use crate::app_state::{LeafContents, LeafSnapshot, PaneNodeSnapshot};
use crate::morning_brief::{self, MorningBriefModel, ReportKind};
use crate::pane_group::PanesLayout;
#[cfg(feature = "local_fs")]
use crate::util::openable_file_type::EditorLayout;
use crate::view_components::{DismissibleToast, ToastLink};
use crate::workspace::WorkspaceAction;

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

    /// Writes the report again in the background. The result comes as a toast with an "Open"
    /// link, so a run that ends while the user types does not take the focus.
    pub(super) fn write_morning_report(&mut self, kind: ReportKind, ctx: &mut ViewContext<Self>) {
        let started = DismissibleToast::default(format!(
            "Claude writes your {} now. This takes about one minute.",
            kind.name()
        ))
        .with_object_id(kind.toast_id().to_owned());
        self.toast_stack.update(ctx, |toast_stack, ctx| {
            toast_stack.add_ephemeral_toast(started, ctx);
        });

        ctx.spawn(morning_brief::write_report(kind), move |me, result, ctx| {
            let toast = match result {
                Ok(path) => DismissibleToast::success(format!("Your {} is ready.", kind.name()))
                    .with_link(
                        ToastLink::new("Open".to_owned())
                            .with_onclick_action(WorkspaceAction::OpenMorningReport { path, kind }),
                    ),
                Err(err) => {
                    DismissibleToast::error(format!("Could not write the {}: {err:#}", kind.name()))
                }
            }
            .with_object_id(kind.toast_id().to_owned());
            me.toast_stack.update(ctx, |toast_stack, ctx| {
                toast_stack.add_persistent_toast(toast, ctx);
            });
        });
    }

    /// Opens the report in a markdown file tab. The tab watches the file, so a new run shows in it.
    pub(super) fn open_morning_report(
        &mut self,
        path: PathBuf,
        kind: ReportKind,
        ctx: &mut ViewContext<Self>,
    ) {
        self.dismiss_older_toasts(kind.toast_id(), ctx);
        #[cfg(feature = "local_fs")]
        self.open_file_notebook(
            warp_util::local_or_remote_path::LocalOrRemotePath::Local(path),
            None,
            EditorLayout::NewTab,
            None,
            ctx,
        );
        #[cfg(not(feature = "local_fs"))]
        let _ = path;
    }
}

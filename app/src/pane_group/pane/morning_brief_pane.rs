use warpui::{AppContext, ModelHandle, SingletonEntity, View, ViewContext, ViewHandle};

use super::notebook_pane::subscribe_to_link_model;
use super::view::PaneView;
use super::{
    DetachType, PaneConfiguration, PaneConfigurationEvent, PaneContent, PaneGroup, PaneId,
    ShareableLink, ShareableLinkError,
};
use crate::app_state::LeafContents;
use crate::morning_brief::{MorningBriefEvent, MorningBriefModel, MorningBriefState};
use crate::notebooks::file::{FileNotebookEvent, FileNotebookView};
use crate::workflows::WorkflowSelectionSource;
use crate::workspace::PaneViewLocator;

const TITLE: &str = "Morning brief";
const LOADING_TEXT: &str = "# Morning brief\n\n_Looking for today's brief…_\n";
const WRITING_TEXT: &str =
    "# Morning brief\n\n_Claude writes your brief now. This takes about one minute._\n";

/// Shows the brief that [`MorningBriefModel`] finds or writes, with the markdown file view.
pub struct MorningBriefPane {
    view: ViewHandle<PaneView<FileNotebookView>>,
    pane_configuration: ModelHandle<PaneConfiguration>,
}

impl MorningBriefPane {
    pub fn new<V: View>(ctx: &mut ViewContext<V>) -> Self {
        let file_view = ctx.add_typed_action_view(|ctx| {
            let mut view = FileNotebookView::new(ctx);
            view.open_static(TITLE, LOADING_TEXT, ctx);
            view
        });
        let pane_configuration = file_view.as_ref(ctx).pane_configuration();
        let view = ctx.add_typed_action_view(|ctx| {
            let pane_id = PaneId::from_morning_brief_pane_ctx(ctx);
            PaneView::new(pane_id, file_view, (), pane_configuration.clone(), ctx)
        });
        Self {
            view,
            pane_configuration,
        }
    }

    fn file_view(&self, ctx: &AppContext) -> ViewHandle<FileNotebookView> {
        self.view.as_ref(ctx).child(ctx)
    }
}

fn show_state(
    file_view: &ViewHandle<FileNotebookView>,
    state: &MorningBriefState,
    ctx: &mut AppContext,
) {
    file_view.update(ctx, |view, ctx| match state {
        MorningBriefState::Idle => {}
        MorningBriefState::Writing => view.open_static(TITLE, WRITING_TEXT, ctx),
        MorningBriefState::Ready { path, .. } => view.open_local(path.clone(), None, ctx),
        MorningBriefState::Failed { message } => {
            let text = format!(
                "# Morning brief\n\nThe brief failed.\n\n```text\n{message}\n```\n\n\
                 Run **Write the morning brief again** from the command palette to try again.\n"
            );
            view.open_static(TITLE, &text, ctx);
        }
    });
}

impl PaneContent for MorningBriefPane {
    fn id(&self) -> PaneId {
        PaneId::from_morning_brief_pane_view(&self.view)
    }

    fn attach(
        &self,
        _group: &PaneGroup,
        focus_handle: crate::pane_group::focus_state::PaneFocusHandle,
        ctx: &mut ViewContext<PaneGroup>,
    ) {
        self.view
            .update(ctx, |view, ctx| view.set_focus_handle(focus_handle, ctx));

        let pane_id = self.id();
        let file_view = self.file_view(ctx);

        ctx.subscribe_to_view(&file_view, move |pane_group, _, event, ctx| match event {
            FileNotebookEvent::RunWorkflow { workflow, source } => {
                ctx.emit(crate::pane_group::Event::RunWorkflow {
                    workflow: workflow.clone(),
                    workflow_source: *source,
                    workflow_selection_source: WorkflowSelectionSource::Notebook,
                    argument_override: None,
                });
            }
            FileNotebookEvent::TitleUpdated => ctx.emit(crate::pane_group::Event::PaneTitleUpdated),
            FileNotebookEvent::FileLoaded => ctx.emit(crate::pane_group::Event::AppStateChanged),
            #[cfg(feature = "local_fs")]
            FileNotebookEvent::OpenFileWithTarget {
                path,
                target,
                line_col,
            } => {
                ctx.emit(crate::pane_group::Event::OpenFileWithTarget {
                    path: path.clone(),
                    target: target.clone(),
                    line_col: *line_col,
                });
            }
            FileNotebookEvent::Pane(pane_event) => {
                pane_group.handle_pane_event(pane_id, pane_event, ctx)
            }
        });
        subscribe_to_link_model(pane_id, &file_view.as_ref(ctx).links(), ctx);
        ctx.subscribe_to_view(&self.view, move |group, _, event, ctx| {
            group.handle_pane_view_event(pane_id, event, ctx);
        });

        // The file view names the pane after the file. Keep the fixed title. `detach` does not
        // undo this subscription, because the pane group has its own subscription to this model.
        ctx.subscribe_to_model(&self.pane_configuration, |_, configuration, event, ctx| {
            if matches!(event, PaneConfigurationEvent::TitleUpdated) {
                configuration.update(ctx, |configuration, ctx| {
                    configuration.set_title(TITLE, ctx)
                });
            }
        });

        let model = MorningBriefModel::handle(ctx);
        let shown_view = file_view.clone();
        ctx.subscribe_to_model(&model, move |_, model, event, ctx| {
            let MorningBriefEvent::StateChanged = event;
            let state = model.as_ref(ctx).state().clone();
            show_state(&shown_view, &state, ctx);
        });
        let state = model.as_ref(ctx).state().clone();
        show_state(&file_view, &state, ctx);

        let locator = PaneViewLocator {
            pane_group_id: ctx.view_id(),
            pane_id,
        };
        let window_id = ctx.window_id();
        model.update(ctx, |model, ctx| {
            model.register_pane(window_id, locator);
            model.check(false, ctx);
        });
    }

    fn detach(
        &self,
        _group: &PaneGroup,
        detach_type: DetachType,
        ctx: &mut ViewContext<PaneGroup>,
    ) {
        let file_view = self.file_view(ctx);
        ctx.unsubscribe_to_view(&file_view);
        ctx.unsubscribe_to_model(&file_view.as_ref(ctx).links());
        ctx.unsubscribe_to_view(&self.view);

        let model = MorningBriefModel::handle(ctx);
        ctx.unsubscribe_to_model(&model);
        let window_id = ctx.window_id();
        model.update(ctx, |model, _| model.deregister_pane(&window_id));

        #[cfg(feature = "local_fs")]
        if matches!(detach_type, DetachType::Closed) {
            file_view.update(ctx, |view, ctx| view.release_file_model(ctx));
        }
        #[cfg(not(feature = "local_fs"))]
        let _ = detach_type;
    }

    fn snapshot(&self, _app: &AppContext) -> LeafContents {
        LeafContents::MorningBrief
    }

    fn has_application_focus(&self, ctx: &mut ViewContext<PaneGroup>) -> bool {
        self.view.is_self_or_child_focused(ctx)
    }

    /// Focus is the daily trigger: the first focus on a new brief day writes the brief.
    fn focus(&self, ctx: &mut ViewContext<PaneGroup>) {
        MorningBriefModel::handle(ctx).update(ctx, |model, ctx| model.check(false, ctx));
        self.file_view(ctx).update(ctx, |view, ctx| view.focus(ctx));
    }

    fn shareable_link(
        &self,
        _ctx: &mut ViewContext<PaneGroup>,
    ) -> Result<ShareableLink, ShareableLinkError> {
        Ok(ShareableLink::Base)
    }

    fn pane_configuration(&self) -> ModelHandle<PaneConfiguration> {
        self.pane_configuration.clone()
    }

    fn is_pane_being_dragged(&self, ctx: &AppContext) -> bool {
        self.view.as_ref(ctx).is_being_dragged()
    }
}

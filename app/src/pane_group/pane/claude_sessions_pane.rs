use warpui::{AppContext, ModelHandle, SingletonEntity, View, ViewContext, ViewHandle};

use super::view::PaneView;
use super::{
    DetachType, PaneConfiguration, PaneContent, PaneGroup, PaneId, ShareableLink,
    ShareableLinkError,
};
use crate::app_state::LeafContents;
use crate::claude_sessions::ClaudeSessionsModel;
use crate::claude_sessions::view::{ClaudeSessionsView, ClaudeSessionsViewEvent};
use crate::workspace::PaneViewLocator;

pub struct ClaudeSessionsPane {
    view: ViewHandle<PaneView<ClaudeSessionsView>>,
    pane_configuration: ModelHandle<PaneConfiguration>,
}

impl ClaudeSessionsPane {
    pub fn new<V: View>(ctx: &mut ViewContext<V>) -> Self {
        let sessions_view = ctx.add_typed_action_view(ClaudeSessionsView::new);
        let pane_configuration = sessions_view.as_ref(ctx).pane_configuration();
        let view = ctx.add_typed_action_view(|ctx| {
            let pane_id = PaneId::from_claude_sessions_pane_ctx(ctx);
            PaneView::new(pane_id, sessions_view, (), pane_configuration.clone(), ctx)
        });
        Self {
            view,
            pane_configuration,
        }
    }

    fn sessions_view(&self, ctx: &AppContext) -> ViewHandle<ClaudeSessionsView> {
        self.view.as_ref(ctx).child(ctx)
    }
}

impl PaneContent for ClaudeSessionsPane {
    fn id(&self) -> PaneId {
        PaneId::from_claude_sessions_pane_view(&self.view)
    }

    fn attach(
        &self,
        _group: &PaneGroup,
        focus_handle: crate::pane_group::focus_state::PaneFocusHandle,
        ctx: &mut ViewContext<PaneGroup>,
    ) {
        self.view
            .update(ctx, |view, ctx| view.set_focus_handle(focus_handle, ctx));

        let sessions_view = self.sessions_view(ctx);
        let pane_id = self.id();
        let pane_group_id = ctx.view_id();
        let window_id = ctx.window_id();

        ctx.subscribe_to_view(&sessions_view, move |pane_group, _, event, ctx| {
            let ClaudeSessionsViewEvent::Pane(pane_event) = event;
            pane_group.handle_pane_event(pane_id, pane_event, ctx)
        });
        ctx.subscribe_to_view(&self.view, move |group, _, event, ctx| {
            group.handle_pane_view_event(pane_id, event, ctx);
        });

        ClaudeSessionsModel::handle(ctx).update(ctx, |model, ctx| {
            model.register_pane(
                window_id,
                PaneViewLocator {
                    pane_group_id,
                    pane_id,
                },
            );
            model.refresh(false, ctx);
        });
    }

    fn detach(
        &self,
        _group: &PaneGroup,
        _detach_type: DetachType,
        ctx: &mut ViewContext<PaneGroup>,
    ) {
        let sessions_view = self.sessions_view(ctx);
        ctx.unsubscribe_to_view(&sessions_view);
        ctx.unsubscribe_to_view(&self.view);

        let window_id = ctx.window_id();
        ClaudeSessionsModel::handle(ctx).update(ctx, |model, _| {
            model.deregister_pane(&window_id);
        });
    }

    fn snapshot(&self, _app: &AppContext) -> LeafContents {
        LeafContents::ClaudeSessions
    }

    fn has_application_focus(&self, ctx: &mut ViewContext<PaneGroup>) -> bool {
        self.view.is_self_or_child_focused(ctx)
    }

    fn focus(&self, ctx: &mut ViewContext<PaneGroup>) {
        ClaudeSessionsModel::handle(ctx).update(ctx, |model, ctx| model.refresh(false, ctx));
        self.sessions_view(ctx)
            .update(ctx, |view, ctx| view.focus(ctx));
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

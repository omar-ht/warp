use warpui::{AppContext, ModelHandle, SingletonEntity, View, ViewContext, ViewHandle};

use super::view::PaneView;
use super::{
    DetachType, PaneConfiguration, PaneContent, PaneGroup, PaneId, ShareableLink,
    ShareableLinkError,
};
use crate::app_state::LeafContents;
use crate::ssh_panel::SshPanelModel;
use crate::ssh_panel::view::{SshPanelView, SshPanelViewEvent};
use crate::workspace::PaneViewLocator;

pub struct SshPanelPane {
    view: ViewHandle<PaneView<SshPanelView>>,
    pane_configuration: ModelHandle<PaneConfiguration>,
}

impl SshPanelPane {
    pub fn new<V: View>(ctx: &mut ViewContext<V>) -> Self {
        let panel_view = ctx.add_typed_action_view(SshPanelView::new);
        let pane_configuration = panel_view.as_ref(ctx).pane_configuration();
        let view = ctx.add_typed_action_view(|ctx| {
            let pane_id = PaneId::from_ssh_panel_pane_ctx(ctx);
            PaneView::new(pane_id, panel_view, (), pane_configuration.clone(), ctx)
        });
        Self {
            view,
            pane_configuration,
        }
    }

    fn panel_view(&self, ctx: &AppContext) -> ViewHandle<SshPanelView> {
        self.view.as_ref(ctx).child(ctx)
    }
}

impl PaneContent for SshPanelPane {
    fn id(&self) -> PaneId {
        PaneId::from_ssh_panel_pane_view(&self.view)
    }

    fn attach(
        &self,
        _group: &PaneGroup,
        focus_handle: crate::pane_group::focus_state::PaneFocusHandle,
        ctx: &mut ViewContext<PaneGroup>,
    ) {
        self.view
            .update(ctx, |view, ctx| view.set_focus_handle(focus_handle, ctx));

        let panel_view = self.panel_view(ctx);
        let pane_id = self.id();
        let pane_group_id = ctx.view_id();
        let window_id = ctx.window_id();

        ctx.subscribe_to_view(&panel_view, move |group, _, event, ctx| match event {
            SshPanelViewEvent::Pane(pane_event) => {
                group.handle_pane_event(pane_id, pane_event, ctx)
            }
        });
        ctx.subscribe_to_view(&self.view, move |group, _, event, ctx| {
            group.handle_pane_view_event(pane_id, event, ctx);
        });

        SshPanelModel::handle(ctx).update(ctx, |model, ctx| {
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
        let panel_view = self.panel_view(ctx);
        ctx.unsubscribe_to_view(&panel_view);
        ctx.unsubscribe_to_view(&self.view);

        let window_id = ctx.window_id();
        SshPanelModel::handle(ctx).update(ctx, |model, _| {
            model.deregister_pane(&window_id);
        });
    }

    fn snapshot(&self, _app: &AppContext) -> LeafContents {
        LeafContents::SshPanel
    }

    fn has_application_focus(&self, ctx: &mut ViewContext<PaneGroup>) -> bool {
        self.view.is_self_or_child_focused(ctx)
    }

    fn focus(&self, ctx: &mut ViewContext<PaneGroup>) {
        SshPanelModel::handle(ctx).update(ctx, |model, ctx| model.refresh(false, ctx));
        self.panel_view(ctx)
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

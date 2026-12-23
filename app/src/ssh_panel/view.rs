//! The pane view that lists the hosts of the SSH hosts panel.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use pathfinder_color::ColorU;
use warp_core::ui::appearance::Appearance;
use warp_core::ui::icons;
use warp_core::ui::theme::color::internal_colors;
use warp_util::path::user_friendly_path;
use warpui::elements::{
    Align, ConstrainedBox, Container, CrossAxisAlignment, Expanded, Fill, Flex, Hoverable,
    MainAxisAlignment, MainAxisSize, MouseStateHandle, ParentElement, ScrollStateHandle,
    Scrollable, ScrollableElement, ScrollbarWidth, Text, UniformList, UniformListState,
};
use warpui::fonts::{Properties, Weight};
use warpui::platform::Cursor;
use warpui::text_layout::ClipConfig;
use warpui::ui_components::components::UiComponent;
use warpui::{
    AppContext, Element, Entity, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext,
};

use super::parse::SshHost;
use super::{PanelState, SshPanelModel, connect_command};
use crate::pane_group::focus_state::PaneFocusHandle;
use crate::pane_group::pane::view::{self, HeaderContent, StandardHeader, StandardHeaderOptions};
use crate::pane_group::{BackingView, PaneConfiguration, PaneEvent, PaneHeaderAction};
use crate::ui_components::buttons::icon_button_with_color;
use crate::workspace::WorkspaceAction;

pub const TITLE: &str = "SSH hosts";
const REFRESH_TOOLTIP: &str = "Read the SSH config again";
const LOADING_TEXT: &str = "Reading your SSH config…";
const EMPTY_TEXT: &str = "Your SSH config has no hosts. Add a \"Host\" block for each server.";
const TUNNEL_LABEL: &str = "Tunnel";
const DETAIL_SEPARATOR: &str = "  ·  ";
/// All rows have this height, because the list measures one row for all.
const ROW_HEIGHT: f32 = 44.;
const ROW_HORIZONTAL_PADDING: f32 = 16.;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshPanelViewEvent {
    Pane(PaneEvent),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshPanelViewAction {}

/// Actions of the pane header's overflow menu (none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshPanelHeaderMenuAction {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshPanelViewCustomAction {
    Refresh,
}

pub struct Row {
    pub name: String,
    pub detail: String,
    /// The command of a click on the row. `None` when the alias is not safe in a shell.
    pub connect: Option<String>,
    /// The command of the "Tunnel" button. `None` when the host has no forwards.
    pub tunnel: Option<String>,
}

struct RowMouseStates {
    row: MouseStateHandle,
    tunnel: MouseStateHandle,
}

pub struct SshPanelView {
    pane_configuration: ModelHandle<PaneConfiguration>,
    focus_handle: Option<PaneFocusHandle>,
    refresh_button_mouse_state: MouseStateHandle,
    rows: Arc<Vec<Row>>,
    /// One for each row. They change only when the rows change.
    row_mouse_states: Arc<Vec<RowMouseStates>>,
    list_state: UniformListState,
    scroll_state: ScrollStateHandle,
}

impl SshPanelView {
    pub fn new(ctx: &mut ViewContext<Self>) -> Self {
        let pane_configuration = ctx.add_model(|_| PaneConfiguration::new(TITLE));
        let model = SshPanelModel::handle(ctx);
        ctx.subscribe_to_model(&model, |me, _, _, ctx| {
            me.rebuild_rows(ctx);
        });
        let mut view = Self {
            pane_configuration,
            focus_handle: None,
            refresh_button_mouse_state: MouseStateHandle::default(),
            rows: Arc::new(Vec::new()),
            row_mouse_states: Arc::new(Vec::new()),
            list_state: UniformListState::new(),
            scroll_state: Arc::new(Mutex::new(Default::default())),
        };
        view.rebuild_rows(ctx);
        view
    }

    pub fn pane_configuration(&self) -> ModelHandle<PaneConfiguration> {
        self.pane_configuration.clone()
    }

    pub fn focus(&mut self, ctx: &mut ViewContext<Self>) {
        ctx.focus_self();
    }

    fn rebuild_rows(&mut self, ctx: &mut ViewContext<Self>) {
        let rows: Vec<Row> = match SshPanelModel::as_ref(ctx).state() {
            PanelState::Ready(hosts) => hosts.iter().map(build_row).collect(),
            PanelState::Loading | PanelState::NoConfig { .. } => Vec::new(),
        };
        self.row_mouse_states = Arc::new(
            rows.iter()
                .map(|_| RowMouseStates {
                    row: MouseStateHandle::default(),
                    tunnel: MouseStateHandle::default(),
                })
                .collect(),
        );
        self.rows = Arc::new(rows);
        ctx.notify();
    }

    fn render_message(&self, text: String, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let theme = appearance.theme();
        Align::new(
            Text::new_inline(text, appearance.ui_font_family(), appearance.ui_font_size())
                .with_color(internal_colors::text_sub(theme, theme.background()))
                .finish(),
        )
        .finish()
    }

    fn render_list(&self, app: &AppContext) -> Box<dyn Element> {
        let theme = Appearance::as_ref(app).theme();
        let rows = self.rows.clone();
        let mouse_states = self.row_mouse_states.clone();
        let list = UniformList::new(
            self.list_state.clone(),
            rows.len(),
            move |range: Range<usize>, app: &AppContext| {
                range
                    .filter_map(|index| {
                        let row = rows.get(index)?;
                        let states = mouse_states.get(index)?;
                        Some(render_row(
                            row,
                            states.row.clone(),
                            states.tunnel.clone(),
                            app,
                        ))
                    })
                    .collect::<Vec<_>>()
                    .into_iter()
            },
        )
        .finish_scrollable();

        Scrollable::vertical(
            self.scroll_state.clone(),
            list,
            ScrollbarWidth::Auto,
            theme.nonactive_ui_detail().into(),
            theme.active_ui_detail().into(),
            Fill::None,
        )
        .with_overlayed_scrollbar()
        .finish()
    }

    fn render_refresh_button(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let theme = appearance.theme();
        let ui_builder = appearance.ui_builder().clone();
        icon_button_with_color(
            appearance,
            icons::Icon::Refresh,
            false,
            self.refresh_button_mouse_state.clone(),
            internal_colors::text_sub(theme, theme.background()).into(),
        )
        .with_tooltip(move || {
            ui_builder
                .tool_tip(REFRESH_TOOLTIP.to_string())
                .build()
                .finish()
        })
        .build()
        .on_click(|ctx, _, _| {
            ctx.dispatch_typed_action::<PaneHeaderAction<
                SshPanelHeaderMenuAction,
                SshPanelViewCustomAction,
            >>(PaneHeaderAction::CustomAction(
                SshPanelViewCustomAction::Refresh,
            ));
        })
        .finish()
    }
}

/// Builds the text and the commands of one row.
pub fn build_row(host: &SshHost) -> Row {
    let mut parts = vec![host.target()];
    if let Some(jump) = &host.proxy_jump {
        parts.push(format!("via {jump}"));
    }
    if host.is_git_only() {
        parts.push("git only, a click tests the key".to_owned());
    }
    if !host.forwards.is_empty() {
        let forwards: Vec<String> = host.forwards.iter().map(|f| f.describe()).collect();
        parts.push(forwards.join(", "));
    }
    let connect = connect_command(host, false);
    if connect.is_none() {
        parts.push("the alias is not safe for a click".to_owned());
    }
    Row {
        name: host.alias.clone(),
        detail: parts.join(DETAIL_SEPARATOR),
        connect,
        tunnel: if host.forwards.is_empty() {
            None
        } else {
            connect_command(host, true)
        },
    }
}

fn render_row(
    row: &Row,
    row_mouse_state: MouseStateHandle,
    tunnel_mouse_state: MouseStateHandle,
    app: &AppContext,
) -> Box<dyn Element> {
    let appearance = Appearance::as_ref(app);
    let theme = appearance.theme();
    let font_family = appearance.ui_font_family();
    let font_size = appearance.ui_font_size();
    let main_color: ColorU = theme.main_text_color(theme.background()).into();
    let sub_color = internal_colors::text_sub(theme, theme.background());
    let accent: ColorU = theme.accent().into();
    let hover_background = theme.surface_overlay_1();

    let name = Text::new_inline(row.name.clone(), font_family, font_size + 1.)
        .with_color(main_color)
        .with_style(Properties::default().weight(Weight::Bold))
        .with_clip(ClipConfig::end())
        .finish();
    let detail = Text::new_inline(row.detail.clone(), font_family, font_size - 1.)
        .with_color(sub_color)
        .with_clip(ClipConfig::end())
        .finish();
    let content = Flex::column()
        .with_main_axis_alignment(MainAxisAlignment::Center)
        .with_main_axis_size(MainAxisSize::Max)
        .with_cross_axis_alignment(CrossAxisAlignment::Start)
        .with_spacing(2.)
        .with_child(name)
        .with_child(detail)
        .finish();

    let connect = row.connect.clone();
    let mut main = Hoverable::new(row_mouse_state, move |state| {
        let mut container = Container::new(content).with_horizontal_padding(ROW_HORIZONTAL_PADDING);
        if state.is_hovered() {
            container = container.with_background(hover_background);
        }
        ConstrainedBox::new(container.finish())
            .with_height(ROW_HEIGHT)
            .finish()
    });
    if let Some(command) = connect {
        main = main
            .with_cursor(Cursor::PointingHand)
            .on_click(move |ctx, _, _| {
                ctx.dispatch_typed_action(WorkspaceAction::RunSshCommand {
                    command: command.clone(),
                });
            });
    }

    let mut line = Flex::row()
        .with_cross_axis_alignment(CrossAxisAlignment::Center)
        .with_child(Expanded::new(1., main.finish()).finish());
    if let Some(command) = row.tunnel.clone() {
        let tunnel = Hoverable::new(tunnel_mouse_state, move |state| {
            let label = Text::new_inline(TUNNEL_LABEL, font_family, font_size - 1.)
                .with_color(accent)
                .finish();
            let mut container = Container::new(label)
                .with_horizontal_padding(10.)
                .with_vertical_padding(4.);
            if state.is_hovered() {
                container = container.with_background(hover_background);
            }
            container.finish()
        })
        .with_cursor(Cursor::PointingHand)
        .on_click(move |ctx, _, _| {
            ctx.dispatch_typed_action(WorkspaceAction::RunSshCommand {
                command: command.clone(),
            });
        })
        .finish();
        line = line.with_child(
            Container::new(tunnel)
                .with_padding_right(ROW_HORIZONTAL_PADDING)
                .finish(),
        );
    }
    line.finish()
}

impl Entity for SshPanelView {
    type Event = SshPanelViewEvent;
}

impl View for SshPanelView {
    fn ui_name() -> &'static str {
        "SshPanelView"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        match SshPanelModel::as_ref(app).state() {
            PanelState::Loading => self.render_message(LOADING_TEXT.to_owned(), app),
            PanelState::NoConfig { config_file } => {
                let home = dirs::home_dir().map(|home| home.to_string_lossy().into_owned());
                let path = config_file.to_string_lossy();
                let path = user_friendly_path(&path, home.as_deref());
                self.render_message(format!("Add your servers to {path}."), app)
            }
            PanelState::Ready(_) if self.rows.is_empty() => {
                self.render_message(EMPTY_TEXT.to_owned(), app)
            }
            PanelState::Ready(_) => self.render_list(app),
        }
    }
}

impl TypedActionView for SshPanelView {
    type Action = SshPanelViewAction;

    fn handle_action(&mut self, action: &Self::Action, _ctx: &mut ViewContext<Self>) {
        match *action {}
    }
}

impl BackingView for SshPanelView {
    type PaneHeaderOverflowMenuAction = SshPanelHeaderMenuAction;
    type CustomAction = SshPanelViewCustomAction;
    type AssociatedData = ();

    fn handle_pane_header_overflow_menu_action(
        &mut self,
        _action: &Self::PaneHeaderOverflowMenuAction,
        _ctx: &mut ViewContext<Self>,
    ) {
    }

    fn handle_custom_action(
        &mut self,
        custom_action: &Self::CustomAction,
        ctx: &mut ViewContext<Self>,
    ) {
        match custom_action {
            SshPanelViewCustomAction::Refresh => {
                SshPanelModel::handle(ctx).update(ctx, |model, ctx| model.refresh(true, ctx));
            }
        }
    }

    fn close(&mut self, ctx: &mut ViewContext<Self>) {
        ctx.emit(SshPanelViewEvent::Pane(PaneEvent::Close));
    }

    fn focus_contents(&mut self, ctx: &mut ViewContext<Self>) {
        self.focus(ctx);
    }

    fn render_header_content(
        &self,
        _ctx: &view::HeaderRenderContext<'_>,
        app: &AppContext,
    ) -> HeaderContent {
        HeaderContent::Standard(StandardHeader {
            title: TITLE.to_string(),
            title_secondary: None,
            title_style: None,
            title_clip_config: ClipConfig::start(),
            title_max_width: None,
            left_of_title: None,
            right_of_title: None,
            left_of_overflow: Some(self.render_refresh_button(app)),
            options: StandardHeaderOptions {
                always_show_icons: true,
                ..StandardHeaderOptions::default()
            },
        })
    }

    fn set_focus_handle(&mut self, focus_handle: PaneFocusHandle, _ctx: &mut ViewContext<Self>) {
        self.focus_handle = Some(focus_handle);
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;

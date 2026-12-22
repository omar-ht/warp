//! The pane view that lists Claude Code sessions by folder.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Local};
use pathfinder_color::ColorU;
use warp_core::ui::appearance::Appearance;
use warp_core::ui::icons;
use warp_core::ui::theme::color::internal_colors;
use warp_util::path::user_friendly_path;
use warpui::elements::{
    Align, ConstrainedBox, Container, CrossAxisAlignment, Fill, Flex, Hoverable, MainAxisAlignment,
    MainAxisSize, MouseStateHandle, ParentElement, ScrollStateHandle, Scrollable,
    ScrollableElement, ScrollbarWidth, Text, UniformList, UniformListState,
};
use warpui::fonts::{Properties, Weight};
use warpui::platform::Cursor;
use warpui::text_layout::ClipConfig;
use warpui::ui_components::components::UiComponent;
use warpui::{
    AppContext, Element, Entity, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext,
};

use super::ClaudeSessionsModel;
use super::scan::ProjectGroup;
use crate::pane_group::focus_state::PaneFocusHandle;
use crate::pane_group::pane::view::{self, HeaderContent, StandardHeader, StandardHeaderOptions};
use crate::pane_group::{BackingView, PaneConfiguration, PaneEvent, PaneHeaderAction};
use crate::ui_components::buttons::icon_button_with_color;
use crate::util::time_format::format_approx_duration_from_now;
use crate::workspace::WorkspaceAction;

pub const TITLE: &str = "Claude sessions";
const REFRESH_TOOLTIP: &str = "Read the sessions again";
const LOADING_TEXT: &str = "Reading your Claude Code sessions…";
const EMPTY_TEXT: &str = "No Claude Code sessions found in ~/.claude/projects.";
const NO_TITLE: &str = "(no title)";
const MISSING_FOLDER_SUFFIX: &str = " (folder not found)";
/// All rows have this height, because the list measures one row for all.
const ROW_HEIGHT: f32 = 44.;
const ROW_HORIZONTAL_PADDING: f32 = 16.;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaudeSessionsViewEvent {
    Pane(PaneEvent),
}

/// Actions of the pane header's overflow menu (none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaudeSessionsViewAction {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaudeSessionsViewCustomAction {
    Refresh,
}

enum Row {
    Folder {
        label: String,
    },
    Session {
        title: String,
        detail: String,
        /// `None` when the folder no longer exists, because `--resume` works only there.
        resume: Option<(PathBuf, String)>,
    },
}

pub struct ClaudeSessionsView {
    pane_configuration: ModelHandle<PaneConfiguration>,
    focus_handle: Option<PaneFocusHandle>,
    refresh_button_mouse_state: MouseStateHandle,
    rows: Arc<Vec<Row>>,
    /// One for each row. They change only when the rows change.
    row_mouse_states: Arc<Vec<MouseStateHandle>>,
    list_state: UniformListState,
    scroll_state: ScrollStateHandle,
}

impl ClaudeSessionsView {
    pub fn new(ctx: &mut ViewContext<Self>) -> Self {
        let pane_configuration = ctx.add_model(|_| PaneConfiguration::new(TITLE));
        let model = ClaudeSessionsModel::handle(ctx);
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
        let home_dir = dirs::home_dir().map(|home| home.to_string_lossy().into_owned());
        let rows = build_rows(
            ClaudeSessionsModel::as_ref(ctx).groups(),
            home_dir.as_deref(),
        );
        self.row_mouse_states =
            Arc::new(rows.iter().map(|_| MouseStateHandle::default()).collect());
        self.rows = Arc::new(rows);
        ctx.notify();
    }

    fn render_message(&self, text: &str, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let theme = appearance.theme();
        Align::new(
            Text::new_inline(
                text.to_owned(),
                appearance.ui_font_family(),
                appearance.ui_font_size(),
            )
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
                        let mouse_state = mouse_states.get(index)?.clone();
                        Some(render_row(row, mouse_state, app))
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
                ClaudeSessionsViewAction,
                ClaudeSessionsViewCustomAction,
            >>(PaneHeaderAction::CustomAction(
                ClaudeSessionsViewCustomAction::Refresh,
            ));
        })
        .finish()
    }
}

fn build_rows(groups: &[ProjectGroup], home_dir: Option<&str>) -> Vec<Row> {
    let mut rows = Vec::new();
    for group in groups {
        let path = group.cwd.to_string_lossy();
        let mut label = user_friendly_path(&path, home_dir).into_owned();
        if !group.cwd_exists {
            label.push_str(MISSING_FOLDER_SUFFIX);
        }
        rows.push(Row::Folder { label });
        for session in &group.sessions {
            let age = format_approx_duration_from_now(DateTime::<Local>::from(session.modified));
            let detail = match &session.git_branch {
                Some(branch) => format!("{branch}  ·  {age}"),
                None => age,
            };
            rows.push(Row::Session {
                title: session.title.clone().unwrap_or_else(|| NO_TITLE.to_owned()),
                detail,
                resume: group
                    .cwd_exists
                    .then(|| (session.cwd.clone(), session.id.clone())),
            });
        }
    }
    rows
}

fn render_row(row: &Row, mouse_state: MouseStateHandle, app: &AppContext) -> Box<dyn Element> {
    let appearance = Appearance::as_ref(app);
    let theme = appearance.theme();
    let font_family = appearance.ui_font_family();
    let font_size = appearance.ui_font_size();
    let main_color: ColorU = theme.main_text_color(theme.background()).into();
    let sub_color = internal_colors::text_sub(theme, theme.background());

    match row {
        Row::Folder { label } => {
            let text = Text::new_inline(label.clone(), font_family, font_size)
                .with_color(sub_color)
                .with_style(Properties::default().weight(Weight::Bold))
                .with_clip(ClipConfig::start())
                .finish();
            ConstrainedBox::new(
                Container::new(
                    Flex::column()
                        .with_main_axis_alignment(MainAxisAlignment::End)
                        .with_main_axis_size(MainAxisSize::Max)
                        .with_child(text)
                        .finish(),
                )
                .with_horizontal_padding(ROW_HORIZONTAL_PADDING)
                .with_padding_bottom(6.)
                .finish(),
            )
            .with_height(ROW_HEIGHT)
            .finish()
        }
        Row::Session {
            title,
            detail,
            resume,
        } => {
            let enabled = resume.is_some();
            let title_color = if enabled { main_color } else { sub_color };
            let title = Text::new_inline(title.clone(), font_family, font_size + 1.)
                .with_color(title_color)
                .with_clip(ClipConfig::end())
                .finish();
            let detail = Text::new_inline(detail.clone(), font_family, font_size - 1.)
                .with_color(sub_color)
                .with_clip(ClipConfig::end())
                .finish();
            let content = Flex::column()
                .with_main_axis_alignment(MainAxisAlignment::Center)
                .with_main_axis_size(MainAxisSize::Max)
                .with_cross_axis_alignment(CrossAxisAlignment::Start)
                .with_spacing(2.)
                .with_child(title)
                .with_child(detail)
                .finish();
            let hover_background = theme.surface_overlay_1();
            let mut hoverable = Hoverable::new(mouse_state, move |state| {
                let mut container =
                    Container::new(content).with_horizontal_padding(ROW_HORIZONTAL_PADDING + 8.);
                if enabled && state.is_hovered() {
                    container = container.with_background(hover_background);
                }
                ConstrainedBox::new(container.finish())
                    .with_height(ROW_HEIGHT)
                    .finish()
            });
            if let Some((cwd, session_id)) = resume.clone() {
                hoverable =
                    hoverable
                        .with_cursor(Cursor::PointingHand)
                        .on_click(move |ctx, _, _| {
                            ctx.dispatch_typed_action(WorkspaceAction::ResumeClaudeSession {
                                cwd: cwd.clone(),
                                session_id: session_id.clone(),
                            });
                        });
            }
            hoverable.finish()
        }
    }
}

impl Entity for ClaudeSessionsView {
    type Event = ClaudeSessionsViewEvent;
}

impl View for ClaudeSessionsView {
    fn ui_name() -> &'static str {
        "ClaudeSessionsView"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        if !ClaudeSessionsModel::as_ref(app).is_loaded() {
            return self.render_message(LOADING_TEXT, app);
        }
        if self.rows.is_empty() {
            return self.render_message(EMPTY_TEXT, app);
        }
        self.render_list(app)
    }
}

impl TypedActionView for ClaudeSessionsView {
    type Action = ClaudeSessionsViewAction;

    fn handle_action(&mut self, _action: &Self::Action, _ctx: &mut ViewContext<Self>) {}
}

impl BackingView for ClaudeSessionsView {
    type PaneHeaderOverflowMenuAction = ClaudeSessionsViewAction;
    type CustomAction = ClaudeSessionsViewCustomAction;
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
            ClaudeSessionsViewCustomAction::Refresh => {
                ClaudeSessionsModel::handle(ctx).update(ctx, |model, ctx| model.refresh(true, ctx));
            }
        }
    }

    fn close(&mut self, ctx: &mut ViewContext<Self>) {
        ctx.emit(ClaudeSessionsViewEvent::Pane(PaneEvent::Close));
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

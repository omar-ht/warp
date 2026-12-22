//! The pane view that lists the git repos of the Git panel.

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

use super::scan::StatusSummary;
use super::{GitPanelModel, PanelState, RepoRow};
use crate::pane_group::focus_state::PaneFocusHandle;
use crate::pane_group::pane::view::{self, HeaderContent, StandardHeader, StandardHeaderOptions};
use crate::pane_group::{BackingView, PaneConfiguration, PaneEvent, PaneHeaderAction};
use crate::ui_components::buttons::icon_button_with_color;
use crate::util::time_format::format_approx_duration_from_now;

pub const TITLE: &str = "Git repos";
const REFRESH_TOOLTIP: &str = "Read the repos again";
const LOADING_TEXT: &str = "Reading your git repos…";
const EMPTY_TEXT: &str = "No git repos found in the folders of the roots file.";
const DETAIL_SEPARATOR: &str = "  ·  ";
/// All rows have this height, because the list measures one row for all.
const ROW_HEIGHT: f32 = 44.;
const ROW_HORIZONTAL_PADDING: f32 = 16.;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitPanelViewEvent {
    Pane(PaneEvent),
    OpenRepo(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitPanelViewAction {
    OpenRepo(PathBuf),
}

/// Actions of the pane header's overflow menu (none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitPanelHeaderMenuAction {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitPanelViewCustomAction {
    Refresh,
}

struct Row {
    path: PathBuf,
    name: String,
    detail: String,
    /// The repo has changes or commits that are not in sync with its upstream.
    needs_attention: bool,
}

pub struct GitPanelView {
    pane_configuration: ModelHandle<PaneConfiguration>,
    focus_handle: Option<PaneFocusHandle>,
    refresh_button_mouse_state: MouseStateHandle,
    rows: Arc<Vec<Row>>,
    /// One for each row. They change only when the rows change.
    row_mouse_states: Arc<Vec<MouseStateHandle>>,
    list_state: UniformListState,
    scroll_state: ScrollStateHandle,
}

impl GitPanelView {
    pub fn new(ctx: &mut ViewContext<Self>) -> Self {
        let pane_configuration = ctx.add_model(|_| PaneConfiguration::new(TITLE));
        let model = GitPanelModel::handle(ctx);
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
        let rows: Vec<Row> = match GitPanelModel::as_ref(ctx).state() {
            PanelState::Ready(repos) => repos.iter().map(build_row).collect(),
            PanelState::Loading | PanelState::NoRoots { .. } => Vec::new(),
        };
        self.row_mouse_states =
            Arc::new(rows.iter().map(|_| MouseStateHandle::default()).collect());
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
                GitPanelHeaderMenuAction,
                GitPanelViewCustomAction,
            >>(PaneHeaderAction::CustomAction(
                GitPanelViewCustomAction::Refresh,
            ));
        })
        .finish()
    }
}

fn build_row(repo: &RepoRow) -> Row {
    let age = repo
        .last_commit
        .map(|time| format_approx_duration_from_now(DateTime::<Local>::from(time)));
    Row {
        path: repo.path.clone(),
        name: repo.name.clone(),
        detail: describe_status(repo.status.as_ref(), age),
        needs_attention: repo
            .status
            .as_ref()
            .is_some_and(|status| status.changed > 0 || status.ahead > 0 || status.behind > 0),
    }
}

/// The second line of a row, for example "main  ·  3 changed  ·  ↑2  ·  last commit 1 day ago".
pub fn describe_status(status: Option<&StatusSummary>, last_commit_age: Option<String>) -> String {
    let mut parts = Vec::new();
    match status {
        None => parts.push("git status failed".to_owned()),
        Some(status) => {
            parts.push(
                status
                    .branch
                    .clone()
                    .unwrap_or_else(|| "detached HEAD".to_owned()),
            );
            parts.push(match status.changed {
                0 => "clean".to_owned(),
                count => format!("{count} changed"),
            });
            parts.push(match (&status.upstream, status.ahead, status.behind) {
                (None, _, _) => "no upstream".to_owned(),
                (Some(_), 0, 0) => "in sync".to_owned(),
                (Some(_), ahead, 0) => format!("↑{ahead}"),
                (Some(_), 0, behind) => format!("↓{behind}"),
                (Some(_), ahead, behind) => format!("↑{ahead} ↓{behind}"),
            });
        }
    }
    if let Some(age) = last_commit_age {
        parts.push(format!("last commit {age}"));
    }
    parts.join(DETAIL_SEPARATOR)
}

fn render_row(row: &Row, mouse_state: MouseStateHandle, app: &AppContext) -> Box<dyn Element> {
    let appearance = Appearance::as_ref(app);
    let theme = appearance.theme();
    let font_family = appearance.ui_font_family();
    let font_size = appearance.ui_font_size();
    let main_color: ColorU = theme.main_text_color(theme.background()).into();
    let sub_color = internal_colors::text_sub(theme, theme.background());
    let detail_color: ColorU = if row.needs_attention {
        theme.accent().into()
    } else {
        sub_color
    };

    let name = Text::new_inline(row.name.clone(), font_family, font_size + 1.)
        .with_color(main_color)
        .with_style(Properties::default().weight(Weight::Bold))
        .with_clip(ClipConfig::end())
        .finish();
    let detail = Text::new_inline(row.detail.clone(), font_family, font_size - 1.)
        .with_color(detail_color)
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
    let hover_background = theme.surface_overlay_1();
    let path = row.path.clone();
    Hoverable::new(mouse_state, move |state| {
        let mut container = Container::new(content).with_horizontal_padding(ROW_HORIZONTAL_PADDING);
        if state.is_hovered() {
            container = container.with_background(hover_background);
        }
        ConstrainedBox::new(container.finish())
            .with_height(ROW_HEIGHT)
            .finish()
    })
    .with_cursor(Cursor::PointingHand)
    .on_click(move |ctx, _, _| {
        ctx.dispatch_typed_action(GitPanelViewAction::OpenRepo(path.clone()));
    })
    .finish()
}

impl Entity for GitPanelView {
    type Event = GitPanelViewEvent;
}

impl View for GitPanelView {
    fn ui_name() -> &'static str {
        "GitPanelView"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        match GitPanelModel::as_ref(app).state() {
            PanelState::Loading => self.render_message(LOADING_TEXT.to_owned(), app),
            PanelState::NoRoots { roots_file } => {
                let home = dirs::home_dir().map(|home| home.to_string_lossy().into_owned());
                let path = roots_file.to_string_lossy();
                let path = user_friendly_path(&path, home.as_deref());
                self.render_message(
                    format!("Add your code folders to {path}, one folder on each line."),
                    app,
                )
            }
            PanelState::Ready(_) if self.rows.is_empty() => {
                self.render_message(EMPTY_TEXT.to_owned(), app)
            }
            PanelState::Ready(_) => self.render_list(app),
        }
    }
}

impl TypedActionView for GitPanelView {
    type Action = GitPanelViewAction;

    fn handle_action(&mut self, action: &Self::Action, ctx: &mut ViewContext<Self>) {
        match action {
            GitPanelViewAction::OpenRepo(path) => {
                ctx.emit(GitPanelViewEvent::OpenRepo(path.clone()));
            }
        }
    }
}

impl BackingView for GitPanelView {
    type PaneHeaderOverflowMenuAction = GitPanelHeaderMenuAction;
    type CustomAction = GitPanelViewCustomAction;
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
            GitPanelViewCustomAction::Refresh => {
                GitPanelModel::handle(ctx).update(ctx, |model, ctx| model.refresh(true, ctx));
            }
        }
    }

    fn close(&mut self, ctx: &mut ViewContext<Self>) {
        ctx.emit(GitPanelViewEvent::Pane(PaneEvent::Close));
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

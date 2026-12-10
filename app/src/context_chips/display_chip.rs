use std::sync::Arc;

use pathfinder_color::ColorU;
use pathfinder_geometry::vector::vec2f;
use warp_core::ui::theme::Fill;
use warp_core::ui::theme::color::internal_colors;
use warpui::elements::{
    Border, ChildAnchor, ChildView, ConstrainedBox, Container, CornerRadius, CrossAxisAlignment,
    Empty, Flex, Hoverable, MouseStateHandle, OffsetPositioning, ParentAnchor, ParentElement,
    ParentOffsetBounds, Radius, Stack, Text,
};
use warpui::fonts::{Properties, Weight};
use warpui::platform::Cursor;
use warpui::ui_components::components::UiComponent;
use warpui::{
    AppContext, Element, Entity, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext,
    ViewHandle,
};

use super::directory_fetcher::{
    DirectoryFetcher, DirectoryFetcherEvent, DirectoryItem, DirectoryType,
};
use super::display_menu::{DisplayChipMenu, FixedFooter, PromptDisplayMenuEvent};
use super::{ChipResult, ChipValue, ContextChipKind, render_text_from_kind};
use crate::appearance::Appearance;
use crate::completer::SessionContext;
use crate::context_chips::node_version_popup::{NodeVersionPopupEvent, NodeVersionPopupView};
use crate::context_chips::spacing;
use crate::terminal::input::{MenuPositioning, MenuPositioningProvider};
use crate::terminal::model_events::ModelEventDispatcher;
use crate::ui_components::icons::Icon;
use crate::util::truncation::truncate_from_beginning;

const CHIP_MARGIN_RIGHT: f32 = 8.;
const UDI_CHIP_MAX_NUM_CHARACTERS: usize = 40;

const CHIP_CORNER_RADIUS: f32 = 4.0;
pub(crate) const CHIP_BORDER_WIDTH: f32 = 1.0;

/// Standard positioning for tooltip overlays on UDI chips
fn udi_tooltip_positioning() -> OffsetPositioning {
    OffsetPositioning::offset_from_parent(
        vec2f(0., -8.),
        ParentOffsetBounds::WindowByPosition,
        ParentAnchor::TopLeft,
        ChildAnchor::BottomLeft,
    )
}

/// Configuration for creating a unified UDI chip
pub(crate) struct UdiChipConfig {
    /// The icon to display
    icon: Option<Icon>,
    /// The color for both icon and text
    color: ColorU,
    /// The text content to display
    text: String,
    /// Whether to truncate text to UDI_CHIP_MAX_NUM_CHARACTERS
    truncate_text: bool,
    border_override: Option<Border>,
    /// When `true`, the chip paints its hover background instead of its
    /// default background. The chip's background is opaque, so callers must
    /// toggle this from their `Hoverable` rather than wrap the chip in an
    /// outer container (which would be occluded).
    hovered: bool,
}

impl UdiChipConfig {
    pub(crate) fn new(color: ColorU, text: String) -> Self {
        Self {
            icon: None,
            color,
            text,
            truncate_text: true,
            border_override: None,
            hovered: false,
        }
    }

    pub(crate) fn new_with_icon(icon: Icon, color: ColorU, text: String) -> Self {
        Self {
            icon: Some(icon),
            color,
            text,
            truncate_text: true,
            border_override: None,
            hovered: false,
        }
    }

    pub(crate) fn with_border_override(mut self, border: Border) -> Self {
        self.border_override = Some(border);
        self
    }

    pub(crate) fn with_hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }
}

#[derive(Debug, Clone)]
pub enum DisplayChipAction {
    CloseMenu,
    ToggleMenu,
}

pub struct DisplayChip {
    mouse_state: MouseStateHandle,
    text: String,
    value: Option<ChipValue>,
    chip_kind: ContextChipKind,
    display_chip_kind: DisplayChipKind,
    menu_positioning_provider: Arc<dyn MenuPositioningProvider>,
}

#[derive(Debug, Clone)]
pub enum DisplayChipKind {
    Text,
    WorkingDirectory {
        show_menu: bool,
        menu_open: bool,
        menu: ViewHandle<DisplayChipMenu>,
        directory_fetcher: ModelHandle<DirectoryFetcher>,
    },
    Ssh,
    Subshell,
    VirtualEnvironment,
    CondaEnvironment,
    NodeVersion {
        popup_open: bool,
        popup: ViewHandle<crate::context_chips::node_version_popup::NodeVersionPopupView>,
    },
}

impl DisplayChipKind {
    pub fn has_open_menu(&self) -> bool {
        match self {
            DisplayChipKind::WorkingDirectory { menu_open, .. } => *menu_open,
            DisplayChipKind::NodeVersion { popup_open, .. } => *popup_open,
            DisplayChipKind::Text
            | DisplayChipKind::Ssh
            | DisplayChipKind::Subshell
            | DisplayChipKind::VirtualEnvironment
            | DisplayChipKind::CondaEnvironment => false,
        }
    }
}

/// Configuration for creating a DisplayChip
#[derive(Clone)]
pub struct DisplayChipConfig {
    pub menu_positioning_provider: Arc<dyn MenuPositioningProvider>,
    pub session_context: Option<SessionContext>,
    pub model_events: ModelHandle<ModelEventDispatcher>,
}

impl DisplayChip {
    /// Convert MenuPositioning to appropriate anchor pair for overlay positioning
    fn positioning_to_anchors(positioning: MenuPositioning) -> (ParentAnchor, ChildAnchor) {
        match positioning {
            MenuPositioning::BelowInputBox => (ParentAnchor::BottomLeft, ChildAnchor::TopLeft),
            MenuPositioning::AboveInputBox => (ParentAnchor::TopLeft, ChildAnchor::BottomLeft),
        }
    }

    pub fn new(
        chip_result: ChipResult,
        config: DisplayChipConfig,
        ctx: &mut ViewContext<Self>,
    ) -> Self {
        let display_chip_kind = match chip_result.kind {
            ContextChipKind::WorkingDirectory => {
                let dir_path = chip_result
                    .value
                    .as_ref()
                    .map(|v| v.to_string())
                    .unwrap_or_default();

                let directory_fetcher = ctx.add_model(|ctx| {
                    DirectoryFetcher::new(dir_path.clone(), config.session_context.clone(), ctx)
                });

                let menu_view = ctx.add_typed_action_view(move |ctx| {
                    DisplayChipMenu::new(
                        Vec::<DirectoryItem>::new(),
                        Some(FixedFooter::new(Arc::new(DirectoryItem {
                            name: "..（上级目录）".to_string(),
                            directory_type: DirectoryType::NavigateToParent,
                        }))), // Show parent directory option
                        ctx,
                    )
                });

                // Subscribe to DirectoryFetcher events to update menu
                ctx.subscribe_to_model(
                    &directory_fetcher,
                    move |display_chip, model, event, ctx| {
                        match event {
                            DirectoryFetcherEvent::DirectoryContentsUpdated => {
                                // Update the existing menu with new directory contents
                                if let DisplayChipKind::WorkingDirectory { menu, .. } =
                                    &mut display_chip.display_chip_kind
                                {
                                    let new_files = model
                                        .read(ctx, |fetcher, _| fetcher.cached_files().to_vec());
                                    // Update the existing menu with new content instead of recreating it
                                    menu.update(ctx, |menu_view, menu_ctx| {
                                        // Update the menu items using the new method
                                        menu_view.update_menu_items(new_files, menu_ctx);
                                    });
                                }
                                ctx.notify();
                            }
                            DirectoryFetcherEvent::FetchStarted => {
                                log::debug!("Directory fetch started");
                            }
                            DirectoryFetcherEvent::FetchCompleted { success } => {
                                log::debug!("Directory fetch completed: success={success}");
                            }
                        }
                    },
                );

                ctx.subscribe_to_view(&menu_view, |me, _, event, ctx| match event {
                    PromptDisplayMenuEvent::MenuAction(generic_event) => {
                        let action_item = generic_event.action_item.clone();
                        let Some(directory_item) =
                            action_item.as_any().downcast_ref::<DirectoryItem>()
                        else {
                            log::warn!("MenuAction event should contain DirectoryItem action item");
                            return;
                        };
                        match directory_item.directory_type {
                            DirectoryType::Directory => {
                                // For directories, navigate action is change directory
                                ctx.emit(PromptDisplayChipEvent::TryExecuteCommand(
                                    PromptChipShellCommand::ChangeDirectory {
                                        dir_name: directory_item.name.clone(),
                                    },
                                ));
                                me.close_working_directory_menu(ctx);
                                ctx.notify();
                            }
                            DirectoryType::TextFile | DirectoryType::OtherFile => {
                                ctx.emit(PromptDisplayChipEvent::OpenFile(
                                    directory_item.name.clone(),
                                ));
                                me.close_working_directory_menu(ctx);
                                ctx.notify();
                            }
                            DirectoryType::NavigateToParent => {
                                ctx.emit(PromptDisplayChipEvent::TryExecuteCommand(
                                    PromptChipShellCommand::ChangeDirectory {
                                        dir_name: "..".to_string(),
                                    },
                                ));
                                me.close_working_directory_menu(ctx);
                                ctx.notify();
                            }
                        }
                    }
                    PromptDisplayMenuEvent::CloseMenu => {
                        me.close_working_directory_menu(ctx);
                        ctx.emit(PromptDisplayChipEvent::ToggleMenu { open: false });
                        ctx.notify();
                    }
                });

                DisplayChipKind::WorkingDirectory {
                    show_menu: true,
                    menu_open: false,
                    menu: menu_view,
                    directory_fetcher,
                }
            }
            ContextChipKind::Ssh => DisplayChipKind::Ssh,
            ContextChipKind::Subshell => DisplayChipKind::Subshell,
            ContextChipKind::VirtualEnvironment => DisplayChipKind::VirtualEnvironment,
            ContextChipKind::CondaEnvironment => DisplayChipKind::CondaEnvironment,
            ContextChipKind::NodeVersion => {
                let current_version = chip_result.value.as_ref().map(|v| v.to_string());
                let model_events = &config.model_events;
                let popup_view = ctx.add_typed_action_view(move |ctx| {
                    NodeVersionPopupView::new(current_version, model_events, ctx)
                });

                ctx.subscribe_to_view(&popup_view, |me, _, event, ctx| match event {
                    NodeVersionPopupEvent::Close => {
                        me.close_node_version_popup(ctx);
                        ctx.focus_self();
                    }
                    NodeVersionPopupEvent::SelectVersion { version } => {
                        ctx.emit(PromptDisplayChipEvent::TryExecuteCommand(
                            PromptChipShellCommand::NvmUse {
                                version: version.clone(),
                            },
                        ));
                        me.close_node_version_popup(ctx);
                        ctx.focus_self();
                    }
                    NodeVersionPopupEvent::InstallLatestNodeVersion => {
                        ctx.emit(PromptDisplayChipEvent::TryExecuteCommand(
                            PromptChipShellCommand::NvmInstallLatestNode,
                        ));
                        me.close_node_version_popup(ctx);
                    }
                });

                DisplayChipKind::NodeVersion {
                    popup_open: false,
                    popup: popup_view,
                }
            }
            _ => DisplayChipKind::Text,
        };

        Self {
            mouse_state: Default::default(),
            text: chip_result
                .value
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_default(),
            value: chip_result.value,
            chip_kind: chip_result.kind,
            display_chip_kind,
            menu_positioning_provider: config.menu_positioning_provider,
        }
    }

    fn close_node_version_popup(&mut self, ctx: &mut ViewContext<'_, DisplayChip>) {
        if let DisplayChipKind::NodeVersion { popup_open, .. } = &mut self.display_chip_kind {
            *popup_open = false;
            ctx.notify();
        }
    }

    pub fn value(&self) -> Option<&ChipValue> {
        self.value.as_ref()
    }

    pub fn chip_kind(&self) -> &ContextChipKind {
        &self.chip_kind
    }

    pub fn display_chip_kind(&self) -> &DisplayChipKind {
        &self.display_chip_kind
    }

    pub fn close_working_directory_menu(&mut self, ctx: &mut ViewContext<Self>) {
        if let DisplayChipKind::WorkingDirectory {
            menu_open, menu, ..
        } = &mut self.display_chip_kind
        {
            *menu_open = false;

            menu.update(ctx, |menu, _| {
                menu.reset_selected_index();
            });
        }
    }

    /// Try to focus an open menu if this chip has one. Returns true if a menu was focused.
    pub fn try_focus_open_menu(&self, ctx: &mut ViewContext<Self>) -> bool {
        match &self.display_chip_kind {
            DisplayChipKind::WorkingDirectory {
                menu_open, menu, ..
            } => {
                if *menu_open {
                    ctx.focus(menu);
                    return true;
                }
            }
            DisplayChipKind::Text
            | DisplayChipKind::Ssh
            | DisplayChipKind::Subshell
            | DisplayChipKind::VirtualEnvironment
            | DisplayChipKind::CondaEnvironment
            | DisplayChipKind::NodeVersion { .. } => {}
        }
        false
    }

    /// Update the session context (useful when it becomes available later)
    pub fn update_session_context(
        &mut self,
        session_context: Option<SessionContext>,
        ctx: &mut ViewContext<Self>,
    ) {
        // If this is a working directory chip, update the DirectoryFetcher's session context
        if let DisplayChipKind::WorkingDirectory {
            directory_fetcher, ..
        } = &self.display_chip_kind
        {
            directory_fetcher.update(ctx, |fetcher, model_ctx| {
                fetcher.update_session_context(session_context, model_ctx);
            });
        }
    }

    fn working_directory_chip(
        &self,
        show_menu: bool,
        menu: &ViewHandle<DisplayChipMenu>,
        menu_open: bool,
        app: &AppContext,
    ) -> Box<dyn Element> {
        // Note: Menu contents are updated via model subscriptions when directory contents change
        let appearance = Appearance::as_ref(app);
        let theme = appearance.theme();

        let mut stack = Stack::new();

        let button = if show_menu {
            let chip_text = self.text.clone();
            let font_color = theme.ansi_fg_cyan();

            Hoverable::new(self.mouse_state.clone(), move |state| {
                let hovered = !menu_open && state.is_hovered();
                let config =
                    UdiChipConfig::new_with_icon(Icon::Folder, font_color, chip_text.clone())
                        .with_hovered(hovered);

                let chip_element = render_udi_chip(config, appearance);
                let mut stack = Stack::new().with_child(chip_element);

                if state.is_hovered() {
                    let tool_tip = appearance
                        .ui_builder()
                        .tool_tip("Change working directory".to_string())
                        .build()
                        .finish();

                    stack.add_positioned_overlay_child(tool_tip, udi_tooltip_positioning());
                }

                stack.finish()
            })
            .on_click(|ctx, _app, _position| {
                ctx.dispatch_typed_action(DisplayChipAction::ToggleMenu);
            })
            .with_cursor(Cursor::PointingHand)
            .finish()
        } else {
            let font_color = theme.ansi_fg_cyan();

            let chip_text = self.text.clone();

            Hoverable::new(self.mouse_state.clone(), move |state| {
                let config =
                    UdiChipConfig::new_with_icon(Icon::Folder, font_color, chip_text.clone());

                let chip_element = render_udi_chip(config, appearance);
                let mut stack = Stack::new().with_child(chip_element);

                if state.is_hovered() {
                    let tool_tip = appearance
                        .ui_builder()
                        .tool_tip("Working directory".to_string())
                        .build()
                        .finish();

                    stack.add_positioned_overlay_child(tool_tip, udi_tooltip_positioning());
                }

                stack.finish()
            })
            .with_cursor(Cursor::Arrow)
            .finish()
        };

        stack.add_child(button);

        if menu_open {
            let positioning = self.menu_positioning_provider.menu_position(app);
            let (parent_anchor, child_anchor) = Self::positioning_to_anchors(positioning);

            let offset = match positioning {
                MenuPositioning::BelowInputBox => vec2f(0., 4.),
                MenuPositioning::AboveInputBox => vec2f(0., -4.),
            };
            stack.add_positioned_overlay_child(
                ChildView::new(menu).finish(),
                OffsetPositioning::offset_from_parent(
                    offset,
                    ParentOffsetBounds::WindowByPosition,
                    parent_anchor,
                    child_anchor,
                ),
            );
        }

        stack.finish()
    }

    fn ssh_chip(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let color = appearance.theme().ansi_fg_blue();

        let config = UdiChipConfig::new_with_icon(Icon::User, color, self.text.clone());
        render_udi_chip(config, appearance)
    }

    fn subshell_chip(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let color = appearance.theme().ansi_fg_blue();
        let config = UdiChipConfig::new_with_icon(Icon::Terminal, color, self.text.clone());

        render_udi_chip(config, appearance)
    }

    fn virtual_environment_chip(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let color = appearance.theme().ansi_fg_yellow();
        let config = UdiChipConfig::new_with_icon(Icon::Terminal, color, self.text.clone());

        render_udi_chip(config, appearance)
    }

    fn conda_environment_chip(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let color = appearance.theme().ansi_fg_yellow();
        let config = UdiChipConfig::new_with_icon(Icon::Terminal, color, self.text.clone());

        render_udi_chip(config, appearance)
    }

    fn node_version_chip(
        &self,
        popup: &ViewHandle<crate::context_chips::node_version_popup::NodeVersionPopupView>,
        popup_open: bool,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);

        let chip_text = self.text.clone();
        let hoverable = Hoverable::new(self.mouse_state.clone(), move |state| {
            let color = appearance.theme().ansi_fg_green();
            let hovered = state.is_hovered() && !popup_open;
            let config = UdiChipConfig::new_with_icon(Icon::NodeJS, color, chip_text.clone())
                .with_hovered(hovered);
            render_udi_chip(config, appearance)
        })
        .on_click(|ctx, _app, _pos| {
            ctx.dispatch_typed_action(DisplayChipAction::ToggleMenu);
        })
        .with_cursor(Cursor::PointingHand)
        .finish();

        let mut stack = Stack::new().with_child(hoverable);
        if popup_open {
            let positioning = self.menu_positioning_provider.menu_position(app);
            let (parent_anchor, child_anchor) = Self::positioning_to_anchors(positioning);
            let offset = match positioning {
                MenuPositioning::BelowInputBox => vec2f(0., 4.),
                MenuPositioning::AboveInputBox => vec2f(0., -4.),
            };
            stack.add_positioned_overlay_child(
                ChildView::new(popup).finish(),
                OffsetPositioning::offset_from_parent(
                    offset,
                    ParentOffsetBounds::WindowByPosition,
                    parent_anchor,
                    child_anchor,
                ),
            );
        }
        stack.finish()
    }

    fn render_chip(&self, app: &AppContext) -> Option<Box<dyn Element>> {
        let appearance = Appearance::as_ref(app);
        let font_family = appearance.ui_font_family();
        let font_size = udi_font_size(appearance);

        match &self.display_chip_kind {
            DisplayChipKind::WorkingDirectory {
                show_menu,
                menu,
                menu_open,
                ..
            } => Some(self.working_directory_chip(*show_menu, menu, *menu_open, app)),
            DisplayChipKind::Ssh => Some(self.ssh_chip(app)),
            DisplayChipKind::Subshell => Some(self.subshell_chip(app)),
            DisplayChipKind::VirtualEnvironment => Some(self.virtual_environment_chip(app)),
            DisplayChipKind::NodeVersion { popup, popup_open } => {
                Some(self.node_version_chip(popup, *popup_open, app))
            }
            DisplayChipKind::CondaEnvironment => Some(self.conda_environment_chip(app)),
            _ => {
                let mut text = Text::new_inline(String::new(), font_family, font_size)
                    .with_line_height_ratio(appearance.line_height_ratio());

                // This is temporary, until we design more generic chip formatting.
                // In sync with `ContextChipKind::display_value`.
                render_text_from_kind(
                    &mut text,
                    self.chip_kind.clone(),
                    self.text.clone(),
                    appearance,
                );

                Some(chip_container(text.finish(), None, appearance).finish())
            }
        }
    }
}

impl Entity for DisplayChip {
    type Event = PromptDisplayChipEvent;
}

impl View for DisplayChip {
    fn ui_name() -> &'static str {
        "DisplayChip"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        match self.render_chip(app) {
            Some(chip) => Container::new(chip)
                .with_margin_right(CHIP_MARGIN_RIGHT)
                .finish(),
            _ => Empty::new().finish(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptChipShellCommand {
    ChangeDirectory { dir_name: String },
    NvmUse { version: String },
    NvmInstallLatestNode,
}

pub enum PromptDisplayChipEvent {
    OpenFile(String),
    ToggleMenu { open: bool },
    TryExecuteCommand(PromptChipShellCommand),
}

impl TypedActionView for DisplayChip {
    type Action = DisplayChipAction;

    fn handle_action(&mut self, action: &DisplayChipAction, ctx: &mut ViewContext<Self>) {
        match action {
            DisplayChipAction::CloseMenu => match &mut self.display_chip_kind {
                DisplayChipKind::WorkingDirectory {
                    menu_open, menu, ..
                } => {
                    *menu_open = false;
                    menu.update(ctx, |menu, _| {
                        menu.reset_selected_index();
                    });
                    ctx.notify();
                }
                DisplayChipKind::Ssh
                | DisplayChipKind::Subshell
                | DisplayChipKind::VirtualEnvironment
                | DisplayChipKind::CondaEnvironment
                | DisplayChipKind::Text => {}
                DisplayChipKind::NodeVersion { popup_open, .. } => {
                    *popup_open = false;
                    ctx.notify();
                }
            },
            DisplayChipAction::ToggleMenu => {
                match &mut self.display_chip_kind {
                    DisplayChipKind::WorkingDirectory {
                        menu,
                        menu_open,
                        directory_fetcher,
                        ..
                    } => {
                        *menu_open = !*menu_open;
                        let is_menu_open = *menu_open;
                        if is_menu_open {
                            // Explicitly refetch directory contents when menu opens
                            directory_fetcher.update(ctx, |fetcher, ctx| {
                                fetcher.refetch_directory(ctx);
                            });
                            ctx.focus(menu);
                        } else {
                            menu.update(ctx, |menu, _| {
                                menu.reset_selected_index();
                            });
                        }
                        ctx.emit(PromptDisplayChipEvent::ToggleMenu { open: is_menu_open });
                        ctx.notify();
                    }
                    DisplayChipKind::NodeVersion { popup, popup_open } => {
                        *popup_open = !*popup_open;
                        let is_open = *popup_open;
                        if is_open {
                            popup.update(ctx, |popup_view, popup_ctx| {
                                popup_view.focus_content(popup_ctx);
                            });
                        } else {
                            ctx.focus_self();
                        }
                        ctx.emit(PromptDisplayChipEvent::ToggleMenu { open: is_open });
                        ctx.notify();
                    }
                    _ => {}
                }
            }
        }
    }
}

pub(crate) fn chip_container(
    content: Box<dyn Element>,
    border_override: Option<Border>,
    appearance: &Appearance,
) -> Container {
    let theme = appearance.theme();
    let border = border_override.unwrap_or(
        Border::all(CHIP_BORDER_WIDTH).with_border_color(internal_colors::neutral_3(theme)),
    );
    // Solid surface fill keeps the chip readable even when its parent isn't
    // `theme.background()` (for example, over an alt-screen CLI agent).
    Container::new(content)
        .with_background(theme.surface_1())
        .with_border(border)
        .with_corner_radius(CornerRadius::with_all(Radius::Pixels(CHIP_CORNER_RADIUS)))
        .with_vertical_padding(spacing::UDI_CHIP_VERTICAL_PADDING)
        .with_horizontal_padding(spacing::UDI_CHIP_HORIZONTAL_PADDING)
}

pub(crate) fn render_udi_chip(config: UdiChipConfig, appearance: &Appearance) -> Box<dyn Element> {
    let font_size = udi_font_size(appearance);
    let icon_size = font_size;

    let mut content = Flex::row().with_cross_axis_alignment(CrossAxisAlignment::Center);

    if let Some(icon) = config.icon {
        content.add_child(
            Container::new(
                ConstrainedBox::new(icon.to_warpui_icon(Fill::Solid(config.color)).finish())
                    .with_height(icon_size)
                    .with_width(icon_size)
                    .finish(),
            )
            .with_margin_right(spacing::UDI_CHIP_ICON_GAP)
            .finish(),
        );
    }

    let display_text = if config.truncate_text {
        truncate_from_beginning(&config.text, UDI_CHIP_MAX_NUM_CHARACTERS)
    } else {
        config.text.clone()
    };

    let font_family = appearance.ui_font_family();

    let rendered_text = Text::new_inline(display_text, font_family, font_size)
        .with_color(Fill::Solid(config.color).into())
        .with_line_height_ratio(appearance.line_height_ratio())
        .with_style(Properties::default().weight(Weight::Semibold));

    content.add_child(rendered_text.finish());

    let mut container = chip_container(content.finish(), config.border_override, appearance);
    if config.hovered {
        container = container.with_background(appearance.theme().surface_2());
    }
    container.finish()
}

pub fn udi_font_size(appearance: &Appearance) -> f32 {
    appearance.monospace_font_size() - 1.
}

#[cfg(test)]
#[path = "display_chip_tests.rs"]
mod tests;

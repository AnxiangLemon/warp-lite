#[path = "appearance_rendering.rs"]
mod rendering;

use std::collections::HashMap;
use std::rc::Rc;

use ::settings::{Setting, ToggleableSetting};
use enum_iterator::all;
use warp_core::ui::theme::color::internal_colors;
use warp_errors::{report_error, report_if_error};
use warpui::elements::{
    Border, ChildView, ConstrainedBox, Container, CornerRadius, CrossAxisAlignment,
    DEFAULT_UI_LINE_HEIGHT_RATIO, Dismiss, Element, Flex, Hoverable, MouseStateHandle,
    ParentElement, Radius, Shrinkable,
};
use warpui::fonts::{FamilyId, FontInfo, Weight};
use warpui::keymap::{ContextPredicate, FixedBinding};
use warpui::platform::{Cursor, GraphicsBackend, SystemTheme};
use warpui::rendering::{FrameRateLimit, RenderingDevice};
use warpui::ui_components::button::ButtonVariant;
use warpui::ui_components::components::{Coords, UiComponent, UiComponentStyles};
use warpui::ui_components::radio_buttons::{
    RadioButtonItem, RadioButtonLayout, RadioButtonStateHandle,
};
use warpui::ui_components::switch::SwitchStateHandle;
use warpui::{
    Action, AppContext, Entity, ModelHandle, SingletonEntity, TypedActionView, UpdateModel, View,
    ViewContext, ViewHandle, WindowId,
};

use self::rendering::{FrameRateLimitWidget, GraphicsBackendWidget, RenderingDeviceWidget};
use super::settings_page::{
    CONTENT_FONT_SIZE, Category, HEADER_PADDING, MatchData, PageType, SettingsPageEvent,
    SettingsPageMeta, SettingsPageViewHandle, SettingsWidget, ToggleState, render_body_item,
    render_body_item_label, render_dropdown_item,
};
use super::{SettingsAction, SettingsSection, ToggleSettingActionPair, flags};
use crate::appearance::{Appearance, AppearanceEvent};
use crate::channel::{Channel, ChannelState};
use crate::editor::{EditorView, Event as EditorEvent, SingleLineEditorOptions, TextOptions};
use crate::features::FeatureFlag;
use crate::settings::{
    AppEditorSettings, CursorBlink, CursorDisplayType, DEFAULT_MONOSPACE_FONT_NAME, FontSettings,
    GPUSettings, InputBoxType, InputModeSettings, InputSettings, MonospaceFontName, PaneSettings,
    ThemeSettings, active_theme_kind, respect_system_theme,
};
use crate::terminal::BlockListSettings;
use crate::terminal::block_list_viewport::InputMode;
use crate::terminal::ligature_settings::LigatureSettings;
use crate::terminal::session_settings::SessionSettings;
use crate::terminal::settings::{SpacingMode, TerminalSettings};
use crate::themes::theme::{self, RespectSystemTheme, SelectedSystemThemes, ThemeKind, WarpTheme};
use crate::themes::theme_chooser::ThemeChooserMode;
use crate::user_config::WarpConfig;
use crate::util::bindings;
use crate::view_components::{Dropdown, DropdownItem, FilterableDropdown, FilterableDropdownEvent};
use crate::window_settings::{WindowSettings, WindowSettingsChangedEvent};
use crate::workspace::WorkspaceAction;
use crate::workspace::tab_settings::{
    TabCloseButtonPosition, TabSettings, WorkspaceDecorationVisibility,
};

const FONT_SIZE_INPUT_BOX_WIDTH: f32 = 80.;
const FONT_FAMILY_DROPDOWN_WIDTH: f32 = 225.;
const FONT_WEIGHT_DROPDOWN_WIDTH: f32 = 100.;
const LINE_HEIGHT_INPUT_BOX_WIDTH: f32 = 80.;
const MIN_FONT_SIZE: usize = 1;
const MAX_FONT_SIZE: usize = 120;
const MIN_LINE_SPACING: f32 = 0.1;
const MAX_LINE_SPACING: f32 = 5.;

const INPUT_MODE_DROPDOWN_WIDTH: f32 = 225.;

fn default_font_label() -> String {
    super::lite_i18n::label(format!("{} (default)", MonospaceFontName::default_value()))
}

pub fn init_actions_from_parent_view<T: Action + Clone>(
    app: &mut AppContext,
    context: &ContextPredicate,
    builder: fn(SettingsAction) -> T,
) {
    // Add all the toggle settings from the Appearance Page that you want to show up on the Command Palette here.
    let mut toggle_binding_pairs = vec![
        ToggleSettingActionPair::new(
            "compact mode",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleCompactMode,
            )),
            context,
            flags::COMPACT_MODE_CONTEXT_FLAG,
        ),
        ToggleSettingActionPair::new(
            "themes: sync with OS",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleRespectSystemTheme,
            )),
            context,
            flags::RESPECT_SYSTEM_THEME_CONTEXT_FLAG,
        ),
    ];

    toggle_binding_pairs.push(
        ToggleSettingActionPair::new(
            "cursor blink",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleCursorBlink,
            )),
            context,
            flags::CURSOR_BLINK_CONTEXT_FLAG,
        )
        .is_supported_on_current_platform(
            AppEditorSettings::as_ref(app)
                .cursor_blink
                .is_supported_on_current_platform(),
        ),
    );

    toggle_binding_pairs.push(
        ToggleSettingActionPair::new(
            "jump to bottom of block button",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleJumpToBottomOfBlockButton,
            )),
            context,
            flags::JUMP_TO_BOTTOM_OF_BLOCK_BUTTON_CONTEXT_FLAG,
        )
        .is_supported_on_current_platform(
            BlockListSettings::as_ref(app)
                .show_jump_to_bottom_of_block_button
                .is_supported_on_current_platform(),
        ),
    );

    toggle_binding_pairs.push(
        ToggleSettingActionPair::new(
            "block dividers",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleShowBlockDividers,
            )),
            context,
            flags::BLOCK_DIVIDERS_CONTEXT_FLAG,
        )
        .is_supported_on_current_platform(
            BlockListSettings::as_ref(app)
                .show_block_dividers
                .is_supported_on_current_platform(),
        ),
    );

    toggle_binding_pairs.push(ToggleSettingActionPair::new(
        "dim inactive panes",
        builder(SettingsAction::AppearancePageToggle(
            AppearancePageAction::ToggleDimInactivePanes,
        )),
        context,
        flags::DIM_INACTIVE_PANES_FLAG,
    ));

    app.register_fixed_bindings(vec![
        FixedBinding::empty(
            "Start Input at the Top".to_string(),
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::SetInputMode {
                    new_mode: InputMode::Waterfall,
                    from_binding: true,
                },
            )),
            context.to_owned(),
        )
        .with_group(bindings::BindingGroup::Settings.as_str()),
    ]);

    app.register_fixed_bindings(vec![
        FixedBinding::empty(
            "Pin Input to the Top".to_string(),
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::SetInputMode {
                    new_mode: InputMode::PinnedToTop,
                    from_binding: true,
                },
            )),
            context.to_owned(),
        )
        .with_group(bindings::BindingGroup::Settings.as_str()),
    ]);

    app.register_fixed_bindings(vec![FixedBinding::empty(
        "Pin Input to the Bottom".to_string(),
        builder(SettingsAction::AppearancePageToggle(
            AppearancePageAction::SetInputMode {
                new_mode: InputMode::PinnedToBottom,
                from_binding: true,
            },
        )),
        context.to_owned(),
    )]);

    // Add command palette entry for toggling between Warp and Classic input modes
    app.register_fixed_bindings(vec![
        FixedBinding::empty(
            "Toggle Input Mode (Warp/Classic)".to_string(),
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleInputMode,
            )),
            context.to_owned(),
        )
        .with_group(bindings::BindingGroup::Settings.as_str()),
    ]);
    toggle_binding_pairs.push(ToggleSettingActionPair::new(
        "open new windows with custom size",
        builder(SettingsAction::AppearancePageToggle(
            AppearancePageAction::ToggleOpenWindowsAtCustomSize,
        )),
        context,
        flags::OPEN_WINDOWS_AT_CUSTOM_SIZE_FLAG,
    ));

    toggle_binding_pairs.push(ToggleSettingActionPair::new(
        "window blur acrylic texture",
        builder(SettingsAction::AppearancePageToggle(
            AppearancePageAction::ToggleBlurTexture,
        )),
        context,
        flags::WINDOW_BLUR_TEXTURE_FLAG,
    ));

    toggle_binding_pairs.push(
        ToggleSettingActionPair::new(
            "tab indicators",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleTabIndicators,
            )),
            context,
            flags::TAB_INDICATORS_FLAG,
        )
        .is_supported_on_current_platform(
            TabSettings::as_ref(app)
                .show_indicators
                .is_supported_on_current_platform(),
        ),
    );

    toggle_binding_pairs.push(
        ToggleSettingActionPair::new(
            "focus follows mouse",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleFocusPaneOnHover,
            )),
            context,
            flags::FOCUS_PANES_ON_HOVER_CONTEXT_FLAG,
        )
        .is_supported_on_current_platform(
            PaneSettings::as_ref(app)
                .focus_panes_on_hover
                .is_supported_on_current_platform(),
        ),
    );

    if FeatureFlag::FullScreenZenMode.is_enabled() {
        // Add bindings for each visibility option.
        app.register_fixed_bindings([
            FixedBinding::empty(
                "Always show tab bar".to_string(),
                builder(SettingsAction::AppearancePageToggle(
                    AppearancePageAction::SetWorkspaceDecorationVisibility(
                        WorkspaceDecorationVisibility::AlwaysShow,
                    ),
                )),
                context.to_owned(),
            )
            .with_group(bindings::BindingGroup::Settings.as_str()),
            FixedBinding::empty(
                "Hide tab bar if fullscreen".to_string(),
                builder(SettingsAction::AppearancePageToggle(
                    AppearancePageAction::SetWorkspaceDecorationVisibility(
                        WorkspaceDecorationVisibility::HideFullscreen,
                    ),
                )),
                context.to_owned(),
            )
            .with_group(bindings::BindingGroup::Settings.as_str()),
            FixedBinding::empty(
                "Only show tab bar on hover".to_string(),
                builder(SettingsAction::AppearancePageToggle(
                    AppearancePageAction::SetWorkspaceDecorationVisibility(
                        WorkspaceDecorationVisibility::OnHover,
                    ),
                )),
                context.to_owned(),
            )
            .with_group(bindings::BindingGroup::Settings.as_str()),
        ]);

        // Add a toggle alias for "Zen mode".
        toggle_binding_pairs.push(
            ToggleSettingActionPair::new(
                "zen mode",
                builder(SettingsAction::AppearancePageToggle(
                    AppearancePageAction::ToggleWorkspaceDecorationVisibility,
                )),
                context,
                flags::HIDE_WORKSPACE_DECORATIONS_CONTEXT_FLAG,
            )
            .is_supported_on_current_platform(
                TabSettings::as_ref(app)
                    .workspace_decoration_visibility
                    .is_supported_on_current_platform(),
            ),
        )
    }

    if FeatureFlag::VerticalTabs.is_enabled() {
        toggle_binding_pairs.push(ToggleSettingActionPair::new(
            "vertical tab layout",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleVerticalTabs,
            )),
            context,
            flags::USE_VERTICAL_TABS_FLAG,
        ));
        toggle_binding_pairs.push(ToggleSettingActionPair::new(
            "show vertical tabs panel in restored windows",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleShowVerticalTabPanelInRestoredWindows,
            )),
            context,
            flags::SHOW_VERTICAL_TAB_PANEL_IN_RESTORED_WINDOWS_FLAG,
        ));
    }

    if FeatureFlag::Ligatures.is_enabled() {
        toggle_binding_pairs.push(ToggleSettingActionPair::new(
            "ligature rendering",
            builder(SettingsAction::AppearancePageToggle(
                AppearancePageAction::ToggleLigatureRendering,
            )),
            context,
            flags::LIGATURE_RENDERING_CONTEXT_FLAG,
        ));
    }

    toggle_binding_pairs.push(ToggleSettingActionPair::new(
        "preserve active tab color for new tabs",
        builder(SettingsAction::AppearancePageToggle(
            AppearancePageAction::TogglePreserveActiveTabColor,
        )),
        context,
        flags::PRESERVE_ACTIVE_TAB_COLOR_FLAG,
    ));

    toggle_binding_pairs.push(ToggleSettingActionPair::new(
        "custom padding in alt-screen",
        builder(SettingsAction::AppearancePageToggle(
            AppearancePageAction::ToggleAltScreenPadding,
        )),
        context,
        flags::ALT_SCREEN_PADDING_FLAG,
    ));

    ToggleSettingActionPair::add_toggle_setting_action_pairs_as_bindings(toggle_binding_pairs, app);
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum FontType {
    Any,
    #[default]
    Monospace,
}

impl FontType {
    fn toggle(self) -> Self {
        match self {
            Self::Monospace => Self::Any,
            Self::Any => Self::Monospace,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppearancePageAction {
    LineHeightEditorResetRatio,
    SetFontSize,
    SetFontWeight(Weight),
    SetLineHeight,
    SetFontFamily(String),
    SetPreferredGraphicsBackend(Option<GraphicsBackend>),
    SetRenderingDevice(RenderingDevice),
    SetFrameRateLimit(FrameRateLimit),
    SetInputMode {
        new_mode: InputMode,
        from_binding: bool,
    },
    SetCursorType(CursorDisplayType),
    SetWorkspaceDecorationVisibility(WorkspaceDecorationVisibility),
    ToggleWorkspaceDecorationVisibility,
    ToggleJumpToBottomOfBlockButton,
    ToggleShowBlockDividers,
    ToggleCompactMode,
    ToggleCursorBlink,
    ToggleRespectSystemTheme,
    ToggleOpenWindowsAtCustomSize,
    ToggleDimInactivePanes,
    ToggleAllAvailableFonts,
    ToggleTabIndicators,
    TogglePreserveActiveTabColor,
    ToggleVerticalTabs,
    ToggleShowVerticalTabPanelInRestoredWindows,
    ToggleLigatureRendering,
    ToggleBlurTexture,
    ToggleFocusPaneOnHover,
    ToggleInputMode,
    ToggleAltScreenPadding,
    SetTabCloseButtonPosition(TabCloseButtonPosition),
}

pub struct AppearanceSettingsPageView {
    page: PageType<Self>,
    graphics_backend_dropdown: ViewHandle<Dropdown<AppearancePageAction>>,
    rendering_device_dropdown: ViewHandle<Dropdown<AppearancePageAction>>,
    frame_rate_limit_dropdown: ViewHandle<Dropdown<AppearancePageAction>>,
    graphics_backend_preference_changed: bool,
    window_id: WindowId,
    font_size_editor: ViewHandle<EditorView>,
    line_height_editor: ViewHandle<EditorView>,
    font_family_dropdown: ViewHandle<FilterableDropdown<AppearancePageAction>>,
    font_weight_dropdown: ViewHandle<Dropdown<AppearancePageAction>>,
    input_mode_dropdown: ViewHandle<Dropdown<AppearancePageAction>>,
    tab_close_button_position_dropdown: ViewHandle<Dropdown<AppearancePageAction>>,
    available_families: HashMap<String, (Option<FamilyId>, FontType)>,
    system_fonts_requested: bool,
    view_font_type: FontType,
}

impl Entity for AppearanceSettingsPageView {
    type Event = SettingsPageEvent;
}

impl TypedActionView for AppearanceSettingsPageView {
    type Action = AppearancePageAction;

    fn handle_action(&mut self, action: &Self::Action, ctx: &mut ViewContext<Self>) {
        use AppearancePageAction::*;

        match action {
            LineHeightEditorResetRatio => self.reset_line_height_ratio(ctx),
            SetRenderingDevice(device) => {
                GPUSettings::handle(ctx).update(ctx, |settings, ctx| {
                    report_if_error!(settings.rendering_device.set_value(*device, ctx));
                });
                ctx.update_rendering_config(|config| config.rendering_device = *device);
            }
            SetFrameRateLimit(limit) => {
                GPUSettings::handle(ctx).update(ctx, |settings, ctx| {
                    report_if_error!(settings.frame_rate_limit.set_value(*limit, ctx));
                });
                ctx.update_rendering_config(|config| config.frame_rate_limit = *limit);
            }
            SetPreferredGraphicsBackend(backend) => {
                GPUSettings::handle(ctx).update(ctx, |settings, ctx| {
                    report_if_error!(settings.preferred_backend.set_value(*backend, ctx));
                });
                ctx.update_rendering_config(|config| config.backend_preference = *backend);
                self.graphics_backend_preference_changed = true;
            }
            SetFontSize => self.set_font_size(ctx),
            SetFontWeight(value) => self.set_font_weight(*value, ctx),
            SetLineHeight => self.set_line_height_ratio(ctx),
            SetFontFamily(name) => self.set_font_family(name, ctx),
            SetWorkspaceDecorationVisibility(value) => {
                self.set_workspace_decoration_visibility(*value, ctx)
            }
            ToggleWorkspaceDecorationVisibility => self.toggle_workspace_decoration_visiblity(ctx),
            ToggleJumpToBottomOfBlockButton => self.toggle_jump_to_bottom_of_block_button(ctx),
            ToggleShowBlockDividers => self.toggle_show_block_dividers(ctx),
            ToggleCompactMode => self.toggle_compact_mode(ctx),
            ToggleCursorBlink => self.toggle_cursor_blink(ctx),
            ToggleOpenWindowsAtCustomSize => self.toggle_open_windows_at_custom_size(ctx),
            ToggleRespectSystemTheme => self.toggle_respect_system_theme(ctx),
            ToggleAllAvailableFonts => self.toggle_all_available_fonts(ctx),
            ToggleDimInactivePanes => self.toggle_dim_inactive_panes(ctx),
            ToggleBlurTexture => self.toggle_blur_texture(ctx),
            SetInputMode {
                new_mode,
                from_binding,
            } => self.set_input_mode(*new_mode, *from_binding, ctx),
            SetCursorType(cursor_display_type) => self.set_cursor_type(*cursor_display_type, ctx),
            ToggleTabIndicators => self.toggle_tab_indicators(ctx),
            TogglePreserveActiveTabColor => self.toggle_preserve_active_tab_color(ctx),
            ToggleVerticalTabs => self.toggle_vertical_tabs(ctx),
            ToggleShowVerticalTabPanelInRestoredWindows => {
                self.toggle_show_vertical_tab_panel_in_restored_windows(ctx)
            }
            ToggleLigatureRendering => self.toggle_ligature_rendering(ctx),
            ToggleFocusPaneOnHover => {
                PaneSettings::handle(ctx).update(ctx, |pane_settings, ctx| {
                    match pane_settings
                        .focus_panes_on_hover
                        .toggle_and_save_value(ctx)
                    {
                        Ok(_) => {}
                        Err(e) => {
                            report_error!(e);
                        }
                    }
                });
                ctx.notify();
            }
            ToggleInputMode => {
                self.toggle_input_mode(ctx);
            }
            ToggleAltScreenPadding => {
                let new_mode = TerminalSettings::as_ref(ctx).alt_screen_padding.toggled();
                TerminalSettings::handle(ctx).update(ctx, |terminal_settings, ctx| {
                    report_if_error!(
                        terminal_settings
                            .alt_screen_padding
                            .set_value(new_mode, ctx)
                    );
                });
            }
            SetTabCloseButtonPosition(position) => {
                self.update_tab_close_button_position(*position, ctx);
            }
        }
    }
}

impl View for AppearanceSettingsPageView {
    fn ui_name() -> &'static str {
        "AppearanceSettingsPage"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        self.page.render(self, app)
    }
}

impl AppearanceSettingsPageView {
    fn editor<F>(
        mut event_handler: F,
        buffer_text: &str,
        ui_font_size: f32,
        ctx: &mut ViewContext<Self>,
    ) -> ViewHandle<EditorView>
    where
        F: 'static + FnMut(&mut AppearanceSettingsPageView, &EditorEvent, &mut ViewContext<Self>),
    {
        let editor = ctx.add_typed_action_view(|ctx| {
            let options = SingleLineEditorOptions {
                text: TextOptions {
                    font_size_override: Some(ui_font_size),
                    ..Default::default()
                },
                ..Default::default()
            };
            EditorView::single_line(options, ctx)
        });

        editor.update(ctx, |editor, ctx| {
            editor.set_buffer_text(buffer_text, ctx);
        });

        ctx.subscribe_to_view(&editor, move |me, _, event, ctx| {
            event_handler(me, event, ctx);
        });

        editor
    }

    pub fn new(ctx: &mut ViewContext<AppearanceSettingsPageView>) -> Self {
        let (ui_font_size, monospace_font_size, line_height_ratio, monospace_font_weight) = {
            let appearance = Appearance::as_ref(ctx);
            (
                appearance.ui_font_size(),
                appearance.monospace_font_size(),
                appearance.line_height_ratio(),
                appearance.monospace_font_weight(),
            )
        };

        let font_size_editor = Self::editor(
            |me, event, ctx| me.handle_font_size_editor_event(event, ctx),
            &format!("{monospace_font_size}"),
            ui_font_size,
            ctx,
        );

        let appearance_handle = Appearance::handle(ctx);
        ctx.subscribe_to_model(&appearance_handle, Self::handle_appearance_update);

        ctx.subscribe_to_model(&PaneSettings::handle(ctx), |_, _, _, ctx| {
            ctx.notify();
        });

        ctx.subscribe_to_model(&TerminalSettings::handle(ctx), |_, _, _, ctx| {
            ctx.notify();
        });

        let block_list_settings_handle = BlockListSettings::handle(ctx);
        ctx.subscribe_to_model(&block_list_settings_handle, |_, _, _, ctx| {
            ctx.notify();
        });

        let ligature_settings_handle = LigatureSettings::handle(ctx);
        ctx.subscribe_to_model(&ligature_settings_handle, |_, _, _, ctx| ctx.notify());

        ctx.subscribe_to_model(&InputModeSettings::handle(ctx), |me, _, _, ctx| {
            me.input_mode_dropdown.update(ctx, |dropdown, ctx| {
                let input_mode = *InputModeSettings::as_ref(ctx).input_mode;
                dropdown
                    .set_selected_by_name(Self::input_mode_dropdown_item_label(input_mode), ctx);
                ctx.notify();
            });
            ctx.notify()
        });

        ctx.subscribe_to_model(&SessionSettings::handle(ctx), |_, _, _, ctx| ctx.notify());
        ctx.subscribe_to_model(&BlockListSettings::handle(ctx), |_, _, _, ctx| ctx.notify());
        ctx.subscribe_to_model(&WindowSettings::handle(ctx), |_, _, event, ctx| {
            if matches!(event, WindowSettingsChangedEvent::ZoomLevel { .. }) {
                let zoom_factor = WindowSettings::as_ref(ctx).zoom_level.as_zoom_factor();
                ctx.set_zoom_factor(zoom_factor);
            }
            ctx.notify();
        });
        ctx.subscribe_to_model(&TabSettings::handle(ctx), |_, _, _, ctx| ctx.notify());

        let line_height_editor = Self::editor(
            |me, event, ctx| me.handle_line_editor_event(event, ctx),
            &format!("{line_height_ratio}"),
            ui_font_size,
            ctx,
        );

        // Don't load all available system fonts in integration tests; we don't
        // have any integration tests which interact with the font dropdown, and
        // loading them in the background slows down test execution.

        let font_family_dropdown = ctx.add_typed_action_view(|ctx| {
            let mut dropdown = FilterableDropdown::new(ctx);
            dropdown.set_placeholder(super::lite_i18n::text("Search fonts"), ctx);
            dropdown.set_top_bar_max_width(FONT_FAMILY_DROPDOWN_WIDTH);
            dropdown.set_menu_width(FONT_FAMILY_DROPDOWN_WIDTH, ctx);

            // Initialize dropdown with the default font in case system fonts failed to load.
            dropdown.add_items(vec![Self::default_font_item(ctx)], ctx);
            dropdown.set_selected_by_index(0, ctx);
            dropdown
        });

        ctx.subscribe_to_view(&font_family_dropdown, |me, _, event, ctx| {
            if matches!(event, FilterableDropdownEvent::ToggleExpanded) {
                me.request_system_fonts(ctx);
            }
        });

        let font_weight_dropdown = ctx.add_typed_action_view(|ctx| {
            let mut dropdown = Dropdown::new(ctx);
            dropdown.set_top_bar_max_width(FONT_WEIGHT_DROPDOWN_WIDTH);
            dropdown.set_menu_width(FONT_WEIGHT_DROPDOWN_WIDTH, ctx);

            let selectable_weights = [Weight::Normal, Weight::Bold];
            let items = selectable_weights
                .iter()
                .map(|weight| {
                    DropdownItem::new(
                        super::lite_i18n::label(weight.to_string()),
                        AppearancePageAction::SetFontWeight(*weight),
                    )
                })
                .collect();
            dropdown.add_items(items, ctx);
            dropdown.set_selected_by_name(
                super::lite_i18n::label(monospace_font_weight.to_string()),
                ctx,
            );
            dropdown
        });

        let input_mode_dropdown = ctx.add_typed_action_view(|ctx| {
            let mut dropdown = Dropdown::new(ctx);
            dropdown.set_top_bar_max_width(INPUT_MODE_DROPDOWN_WIDTH);
            dropdown.set_menu_width(INPUT_MODE_DROPDOWN_WIDTH, ctx);

            let values = vec![
                InputMode::PinnedToBottom,
                InputMode::Waterfall,
                InputMode::PinnedToTop,
            ];
            let current_value = *InputModeSettings::as_ref(ctx).input_mode.value();
            let selected_index: usize = values
                .iter()
                .position(|val| *val == current_value)
                .unwrap_or_else(|| {
                    report_error!("Could not find current InputMode value in dropdown option list");
                    0
                });

            dropdown.add_items(
                values
                    .into_iter()
                    .map(|val| {
                        DropdownItem::new(
                            Self::input_mode_dropdown_item_label(val),
                            AppearancePageAction::SetInputMode {
                                new_mode: val,
                                from_binding: false,
                            },
                        )
                    })
                    .collect(),
                ctx,
            );
            dropdown.set_selected_by_index(selected_index, ctx);

            dropdown
        });

        ctx.subscribe_to_model(&GPUSettings::handle(ctx), |me, _, _, ctx| {
            me.refresh_rendering_dropdowns(ctx);
            ctx.notify();
        });
        let mut view = AppearanceSettingsPageView {
            page: Self::build_page(),
            graphics_backend_dropdown: ctx.add_typed_action_view(Dropdown::new),
            rendering_device_dropdown: ctx.add_typed_action_view(Dropdown::new),
            frame_rate_limit_dropdown: ctx.add_typed_action_view(Dropdown::new),
            graphics_backend_preference_changed: false,
            window_id: ctx.window_id(),
            font_size_editor,
            line_height_editor,
            font_family_dropdown,
            font_weight_dropdown,
            input_mode_dropdown,
            tab_close_button_position_dropdown: Self::build_tab_close_button_position_dropdown(ctx),
            available_families: Default::default(),
            system_fonts_requested: false,
            view_font_type: Default::default(),
        };
        view.update_font_dropdown(ctx);
        view.refresh_rendering_dropdowns(ctx);
        view
    }

    fn build_page() -> PageType<Self> {
        let mut tabs: Vec<Box<dyn SettingsWidget<View = Self>>> = vec![
            Box::new(TabIndicatorWidget::default()),
            Box::new(TabCloseButtonPositionWidget::default()),
            Box::new(PreserveActiveTabColorWidget::default()),
        ];
        if FeatureFlag::VerticalTabs.is_enabled() {
            tabs.push(Box::new(VerticalTabsWidget::default()));
            tabs.push(Box::new(
                ShowVerticalTabPanelInRestoredWindowsWidget::default(),
            ));
        }
        let mut categories = vec![
            Category::new("主题", vec![Box::new(ThemeSelectWidget::default())]),
            Category::new("字体与字号", vec![Box::new(TerminalFontWidget::default())]),
            Category::new("输入位置", vec![Box::new(InputModeWidget::default())]),
            Category::new("标签页", tabs),
            Category::new(
                "分屏",
                vec![
                    Box::new(DimInactivePanesWidget::default()),
                    Box::new(FocusFollowsMouseWidget::default()),
                ],
            ),
            Category::new(
                "命令块",
                vec![
                    Box::new(CompactModeWidget::default()),
                    Box::new(ShowBlockDividersWidget::default()),
                    Box::new(JumpToBottomOfBlockWidget::default()),
                ],
            ),
            Category::new(
                "光标",
                vec![
                    Box::new(CursorTypeWidget::default()),
                    Box::new(BlinkingCursorWidget::default()),
                ],
            ),
        ];
        if cfg!(windows) {
            categories.push(Category::new(
                "图形渲染",
                vec![
                    Box::new(RenderingDeviceWidget),
                    Box::new(GraphicsBackendWidget::default()),
                    Box::new(FrameRateLimitWidget),
                ],
            ));
        }
        PageType::new_categorized(categories, Some("外观"))
    }

    fn handle_appearance_update(
        &mut self,
        handle: ModelHandle<Appearance>,
        event: &AppearanceEvent,
        ctx: &mut ViewContext<Self>,
    ) {
        match event {
            AppearanceEvent::MonospaceFontFamilyChanged { .. } => {
                self.update_font_dropdown(ctx);
            }
            AppearanceEvent::MonospaceFontSizeChanged { .. } => {
                let font_size = handle.as_ref(ctx).monospace_font_size();
                self.font_size_editor.update(ctx, move |editor, ctx| {
                    editor.set_buffer_text(&format!("{font_size}"), ctx);
                });
            }
            AppearanceEvent::MonospaceFontWeightChanged { .. } => {
                let font_weight = handle.as_ref(ctx).monospace_font_weight();
                self.font_weight_dropdown.update(ctx, |dropdown, ctx| {
                    dropdown.set_selected_by_name(
                        super::lite_i18n::label(font_weight.to_string()),
                        ctx,
                    );
                });
            }
            AppearanceEvent::LineHeightRatioChanged { .. } => {
                let line_height_ratio = handle.as_ref(ctx).line_height_ratio();
                self.line_height_editor.update(ctx, move |editor, ctx| {
                    editor.set_buffer_text(&format!("{line_height_ratio}"), ctx);
                });
            }
            _ => {}
        }

        ctx.notify();
    }

    fn default_font_item<V: View>(ctx: &mut ViewContext<V>) -> DropdownItem<AppearancePageAction> {
        let font_name = MonospaceFontName::default_value();
        let mut initial_dropdown_item = DropdownItem::new(
            default_font_label(),
            AppearancePageAction::SetFontFamily(font_name.clone()),
        );

        // If we're on a non-Linux platform, render the dropdown item in the
        // actual font.  We currently don't do this on Linux because
        // pre-loading all of the fonts is too expensive.
        if cfg!(not(any(target_os = "linux", target_os = "freebsd")))
            && let Some(family_id) = ctx.font_cache().family_id_for_name(&font_name)
        {
            initial_dropdown_item = initial_dropdown_item.with_font_override(family_id);
        }

        initial_dropdown_item
    }

    fn input_mode_dropdown_item_label(val: InputMode) -> &'static str {
        super::lite_i18n::text(match val {
            InputMode::PinnedToBottom => "Pin to the bottom (Warp mode)",
            InputMode::PinnedToTop => "Pin to the top (Reverse mode)",
            InputMode::Waterfall => "Start at the top (Classic mode)",
        })
    }

    fn tab_close_button_position_dropdown_item_label(
        value: TabCloseButtonPosition,
    ) -> &'static str {
        super::lite_i18n::text(match value {
            TabCloseButtonPosition::Right => "Right",
            TabCloseButtonPosition::Left => "Left",
        })
    }

    pub fn handle_font_size_editor_event(
        &mut self,
        event: &EditorEvent,
        ctx: &mut ViewContext<Self>,
    ) {
        match event {
            EditorEvent::Blurred | EditorEvent::Enter => self.set_font_size(ctx),
            EditorEvent::Escape => ctx.emit(SettingsPageEvent::FocusModal),
            _ => {}
        }
    }

    pub fn handle_line_editor_event(&mut self, event: &EditorEvent, ctx: &mut ViewContext<Self>) {
        match event {
            EditorEvent::Blurred | EditorEvent::Enter => self.set_line_height_ratio(ctx),
            EditorEvent::Escape => ctx.emit(SettingsPageEvent::FocusModal),
            _ => {}
        }
    }

    fn set_font_size(&mut self, ctx: &mut ViewContext<Self>) {
        let user_input = self.font_size_editor.as_ref(ctx).buffer_text(ctx);
        if let Ok(num) = user_input.parse::<usize>()
            && (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&num)
        {
            FontSettings::handle(ctx).update(ctx, |font_settings, ctx| {
                report_if_error!(
                    font_settings
                        .monospace_font_size
                        .set_value(num as f32, ctx,)
                );
            });
        }
    }

    pub fn set_font_weight(&mut self, value: Weight, ctx: &mut ViewContext<Self>) {
        FontSettings::handle(ctx).update(ctx, |font_settings, ctx| {
            report_if_error!(font_settings.monospace_font_weight.set_value(value, ctx))
        });
    }

    fn reset_line_height_ratio(&mut self, ctx: &mut ViewContext<Self>) {
        self.line_height_editor.update(ctx, |editor, ctx| {
            editor.set_buffer_text(&format!("{DEFAULT_UI_LINE_HEIGHT_RATIO}"), ctx);
        });

        FontSettings::handle(ctx).update(ctx, |font_settings, ctx| {
            report_if_error!(
                font_settings
                    .line_height_ratio
                    .set_value(DEFAULT_UI_LINE_HEIGHT_RATIO, ctx)
            );
        });
    }

    fn set_line_height_ratio(&mut self, ctx: &mut ViewContext<Self>) {
        let user_input = self.line_height_editor.as_ref(ctx).buffer_text(ctx);
        let Ok(new_line_height) = user_input.parse::<f32>() else {
            return;
        };

        let appearance = Appearance::as_ref(ctx);
        let current_line_height = appearance.ui_builder().line_height_ratio();

        if (current_line_height - new_line_height).abs() > f32::EPSILON
            && (MIN_LINE_SPACING..=MAX_LINE_SPACING).contains(&new_line_height)
        {
            FontSettings::handle(ctx).update(ctx, |font_settings, ctx| {
                report_if_error!(
                    font_settings
                        .line_height_ratio
                        .set_value(new_line_height, ctx)
                );
            });
        }
    }

    pub fn toggle_open_windows_at_custom_size(&mut self, ctx: &mut ViewContext<Self>) {
        WindowSettings::handle(ctx).update(ctx, |window_settings, ctx| {
            let current_val = window_settings.open_windows_at_custom_size.value();
            let new_val: bool = !current_val;
            report_if_error!(
                window_settings
                    .open_windows_at_custom_size
                    .set_value(new_val, ctx)
            );
        });
        ctx.notify();
    }

    fn update_font_dropdown(&mut self, ctx: &mut ViewContext<Self>) {
        let monospace_font_family = Appearance::as_ref(ctx).monospace_font_family();

        self.font_family_dropdown.update(ctx, |dropdown, ctx| {
            // Get the family name of the current monospace font.
            // We check the font_cache for the current monospace family.
            // We also make sure that
            // - If the current monospace family is in our available_families map,
            //   we update its entry to ensure it has the correct family_id
            // - Otherwise, we add a new entry for the current monospace family
            let font_name = ctx
                .font_cache()
                .load_family_name_from_id(monospace_font_family);

            if let Some(font_name) = &font_name {
                self.available_families
                    .entry(font_name.clone())
                    .and_modify(|entry| entry.0 = Some(monospace_font_family))
                    .or_insert((Some(monospace_font_family), FontType::Monospace));
            }
            let font_name = font_name.unwrap_or_default();

            let mut items = self
                .available_families
                .iter()
                .filter_map(|(name, (family, font_type))| {
                    // Only add the item if it's not a default font and then check whether we want
                    // to see it depending on it being monospace and user's preference. We also
                    // want to include the currently selected font, even if it's non-monospace and
                    // user hasn't chosen to view all system fonts.
                    let include_in_dropdown = name != &MonospaceFontName::default_value()
                        && (matches!(self.view_font_type, FontType::Any)
                            || matches!(font_type, FontType::Monospace)
                            || *name == font_name);
                    if include_in_dropdown {
                        let name_move = name.clone();
                        let mut dropdown =
                            DropdownItem::new(name, AppearancePageAction::SetFontFamily(name_move));

                        // If we're on a non-Linux platform, render the dropdown item in the
                        // actual font.  We currently don't do this on Linux because
                        // pre-loading all of the fonts is too expensive.
                        if cfg!(not(any(target_os = "linux", target_os = "freebsd")))
                            && let Some(family_id) = family
                        {
                            dropdown = dropdown.with_font_override(*family_id)
                        }

                        Some(dropdown)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();

            // Sort the font names by alphabetical order.
            items.sort_by(|a, b| a.display_text.cmp(&b.display_text));
            // Prepend the default item
            items.insert(0, Self::default_font_item(ctx));
            dropdown.set_items(items, ctx);

            if !font_name.is_empty() {
                let label = if font_name == MonospaceFontName::default_value() {
                    &default_font_label()
                } else {
                    &font_name
                };
                dropdown.set_selected_by_name(label, ctx);
            }
        });

        ctx.notify();
    }

    fn request_system_fonts(&mut self, ctx: &mut ViewContext<Self>) {
        if self.system_fonts_requested || ChannelState::channel() == Channel::Integration {
            return;
        }
        self.system_fonts_requested = true;
        let fonts = warpui::fonts::Cache::handle(ctx).update(ctx, |font_cache, ctx| {
            font_cache.all_system_fonts(false, ctx)
        });
        ctx.spawn(fonts, Self::set_system_fonts);
    }

    pub fn set_system_fonts(
        &mut self,
        available_families: Vec<(Option<FamilyId>, FontInfo)>,
        ctx: &mut ViewContext<Self>,
    ) {
        self.available_families = available_families
            .into_iter()
            .map(|(family_id, font_info)| {
                let font_type = if font_info.is_monospace {
                    FontType::Monospace
                } else {
                    FontType::Any
                };
                (font_info.family_name, (family_id, font_type))
            })
            .collect();

        // Add Hack font to the available monospace families so user could switch back to it.
        if let Some(family_id) = ctx
            .font_cache()
            .family_id_for_name(DEFAULT_MONOSPACE_FONT_NAME)
        {
            self.available_families.insert(
                String::from(DEFAULT_MONOSPACE_FONT_NAME),
                (Some(family_id), FontType::Monospace),
            );
        }

        self.update_font_dropdown(ctx);
    }

    pub fn set_font_family(&mut self, name: &str, ctx: &mut ViewContext<Self>) {
        FontSettings::handle(ctx).update(ctx, |font_settings, ctx| {
            report_if_error!(
                font_settings
                    .monospace_font_name
                    .set_value(name.to_string(), ctx)
            );
        });
    }

    pub fn toggle_jump_to_bottom_of_block_button(&mut self, ctx: &mut ViewContext<Self>) {
        let block_list_settings = BlockListSettings::handle(ctx);
        let new_value = {
            !*block_list_settings
                .as_ref(ctx)
                .show_jump_to_bottom_of_block_button
                .value()
        };
        ctx.update_model(&block_list_settings, move |block_list_settings, ctx| {
            report_if_error!(
                block_list_settings
                    .show_jump_to_bottom_of_block_button
                    .set_value(new_value, ctx)
            );
        });
    }

    pub fn toggle_show_block_dividers(&mut self, ctx: &mut ViewContext<Self>) {
        let block_list_settings = BlockListSettings::handle(ctx);
        let new_value = { !*block_list_settings.as_ref(ctx).show_block_dividers.value() };
        ctx.update_model(&block_list_settings, move |block_list_settings, ctx| {
            report_if_error!(
                block_list_settings
                    .show_block_dividers
                    .set_value(new_value, ctx)
            );
        });
    }

    pub fn toggle_compact_mode(&mut self, ctx: &mut ViewContext<Self>) {
        TerminalSettings::handle(ctx).update(ctx, |terminal_settings, ctx| {
            let current_value = *terminal_settings.spacing_mode.value();
            report_if_error!(
                terminal_settings
                    .spacing_mode
                    .set_value(current_value.other_mode(), ctx)
            );
        });
    }

    pub fn toggle_cursor_blink(&mut self, ctx: &mut ViewContext<Self>) {
        AppEditorSettings::handle(ctx).update(ctx, |me, ctx| {
            me.toggle_cursor_blink(ctx);
        })
    }

    pub fn toggle_respect_system_theme(&mut self, ctx: &mut ViewContext<Self>) {
        ThemeSettings::handle(ctx).update(ctx, |theme_settings, ctx| {
            report_if_error!(theme_settings.use_system_theme.toggle_and_save_value(ctx));
        });
        ctx.notify();
    }

    pub fn toggle_dim_inactive_panes(&mut self, ctx: &mut ViewContext<Self>) {
        PaneSettings::handle(ctx).update(ctx, |pane_settings, ctx| {
            match pane_settings
                .should_dim_inactive_panes
                .toggle_and_save_value(ctx)
            {
                Ok(_) => {}
                Err(e) => {
                    report_error!(e);
                }
            }
        });
    }

    pub fn toggle_blur_texture(&mut self, ctx: &mut ViewContext<Self>) {
        let blur_enabled = WindowSettings::handle(ctx).read(ctx, |window_settings, _ctx| {
            *window_settings.background_blur_texture.value()
        });
        ctx.windows()
            .set_all_windows_background_blur_texture(!blur_enabled);
        WindowSettings::handle(ctx).update(ctx, |window_settings, ctx| {
            report_if_error!(
                window_settings
                    .background_blur_texture
                    .toggle_and_save_value(ctx)
            );
        });
        ctx.notify();
    }

    pub fn set_input_mode(
        &mut self,
        new_mode: InputMode,
        from_binding: bool,
        ctx: &mut ViewContext<Self>,
    ) {
        InputModeSettings::handle(ctx).update(ctx, |input_mode, ctx| {
            report_if_error!(input_mode.input_mode.set_value(new_mode, ctx));
        });
        let item_name = Self::input_mode_dropdown_item_label(new_mode);

        if from_binding {
            // If this update is from a command palette action, we need to update the dropdown
            // If not, we can't update it because there is a circular view reference, but the dropdown
            // will update it itself.  Not great state management - I think ideally the dropdowns would have
            // a model they are listening to.
            self.input_mode_dropdown.update(ctx, |input_dropdown, ctx| {
                input_dropdown.set_selected_by_name(item_name, ctx);
                ctx.notify();
            });
        }
    }

    fn set_input_type(&mut self, new_type: InputBoxType, ctx: &mut ViewContext<Self>) {
        let old_type = InputSettings::as_ref(ctx).input_type(ctx);

        if old_type != new_type {
            InputSettings::handle(ctx).update(ctx, |input_type_settings, ctx| {
                report_if_error!(input_type_settings.input_box_type.set_value(new_type, ctx));
            });

            // Selecting classic mode must also enable honor_ps1 so the mode takes
            // effect immediately (input_type() requires honor_ps1 to return classic).
            SessionSettings::handle(ctx).update(ctx, |session_settings, ctx| {
                report_if_error!(
                    session_settings
                        .honor_ps1
                        .set_value(new_type == InputBoxType::Classic, ctx)
                );
            });

            ctx.notify();
        }
    }

    fn set_cursor_type(&mut self, new_cursor_type: CursorDisplayType, ctx: &mut ViewContext<Self>) {
        AppEditorSettings::handle(ctx).update(ctx, |app_editor_settings, ctx| {
            report_if_error!(
                app_editor_settings
                    .cursor_display_type
                    .set_value(new_cursor_type, ctx)
            );
        });
    }

    fn toggle_all_available_fonts(&mut self, ctx: &mut ViewContext<Self>) {
        self.view_font_type = self.view_font_type.toggle();
        self.update_font_dropdown(ctx);
    }

    fn toggle_tab_indicators(&mut self, ctx: &mut ViewContext<Self>) {
        let tab_settings = TabSettings::handle(ctx);
        let new_value = { !*tab_settings.as_ref(ctx).show_indicators.value() };

        ctx.update_model(&tab_settings, move |tab_settings, ctx| {
            report_if_error!(tab_settings.show_indicators.set_value(new_value, ctx));
        });
    }

    fn toggle_preserve_active_tab_color(&mut self, ctx: &mut ViewContext<Self>) {
        let tab_settings = TabSettings::handle(ctx);
        let new_value = !*tab_settings.as_ref(ctx).preserve_active_tab_color.value();

        ctx.update_model(&tab_settings, move |tab_settings, ctx| {
            report_if_error!(
                tab_settings
                    .preserve_active_tab_color
                    .set_value(new_value, ctx)
            );
        });
    }

    fn toggle_vertical_tabs(&mut self, ctx: &mut ViewContext<Self>) {
        let tab_settings = TabSettings::handle(ctx);
        let new_value = !*tab_settings.as_ref(ctx).use_vertical_tabs.value();

        ctx.update_model(&tab_settings, move |tab_settings, ctx| {
            report_if_error!(tab_settings.use_vertical_tabs.set_value(new_value, ctx));
        });
    }

    fn toggle_show_vertical_tab_panel_in_restored_windows(&mut self, ctx: &mut ViewContext<Self>) {
        TabSettings::handle(ctx).update(ctx, |settings, ctx| {
            report_if_error!(
                settings
                    .show_vertical_tab_panel_in_restored_windows
                    .toggle_and_save_value(ctx)
            );
        });
    }

    /// Set the workspace decoration visibility to a particular value.
    fn set_workspace_decoration_visibility(
        &mut self,
        new_value: WorkspaceDecorationVisibility,
        ctx: &mut ViewContext<Self>,
    ) {
        TabSettings::handle(ctx).update(ctx, |tab_settings, ctx| {
            report_if_error!(
                tab_settings
                    .workspace_decoration_visibility
                    .set_value(new_value, ctx)
            );
        });
    }

    /// Toggle among the supported workspace decoration visibility values.
    fn toggle_workspace_decoration_visiblity(&mut self, ctx: &mut ViewContext<Self>) {
        TabSettings::handle(ctx).update(ctx, |tab_settings, ctx| {
            let previous_value = *tab_settings.workspace_decoration_visibility.value();
            let new_value = previous_value.toggled();
            report_if_error!(
                tab_settings
                    .workspace_decoration_visibility
                    .set_value(new_value, ctx)
            );
        });
    }

    fn build_tab_close_button_position_dropdown(
        ctx: &mut ViewContext<Self>,
    ) -> ViewHandle<Dropdown<AppearancePageAction>> {
        ctx.add_typed_action_view(|ctx| {
            let mut dropdown = Dropdown::new(ctx);

            let values = [
                TabCloseButtonPosition::Right,
                TabCloseButtonPosition::Left,
            ];

            let current_value = TabSettings::as_ref(ctx).close_button_position;
            let selected_index = values.iter().position(|val| *val == current_value).unwrap_or_else(|| {
                report_error!("Could not find current TabCloseButtonPosition value in dropdown option list");
                0
            });

            dropdown.set_items(values.into_iter().map(|value| {
                DropdownItem::new(Self::tab_close_button_position_dropdown_item_label(value), AppearancePageAction::SetTabCloseButtonPosition(value))
            }).collect(), ctx);
            dropdown.set_selected_by_index(selected_index, ctx);

            dropdown
        })
    }

    fn toggle_ligature_rendering(&mut self, ctx: &mut ViewContext<Self>) {
        if FeatureFlag::Ligatures.is_enabled() {
            let ligature_settings = LigatureSettings::handle(ctx);
            let new_value = !*ligature_settings
                .as_ref(ctx)
                .ligature_rendering_enabled
                .value();

            ligature_settings.update(ctx, |settings, ctx| {
                report_if_error!(
                    settings
                        .ligature_rendering_enabled
                        .set_value(new_value, ctx)
                );
            });
        }
    }

    pub fn toggle_input_mode(&mut self, ctx: &mut ViewContext<Self>) {
        // Get the current input type
        let current_type = InputSettings::as_ref(ctx).input_type(ctx);

        // Toggle between Universal and Classic
        let new_type = match current_type {
            InputBoxType::Universal => InputBoxType::Classic,
            InputBoxType::Classic => InputBoxType::Universal,
        };

        // Update the setting
        self.set_input_type(new_type, ctx);
    }

    pub fn update_tab_close_button_position(
        &mut self,
        position: TabCloseButtonPosition,
        ctx: &mut ViewContext<Self>,
    ) {
        TabSettings::handle(ctx).update(ctx, |tab_settings, ctx| {
            report_if_error!(tab_settings.close_button_position.set_value(position, ctx));
        });
        ctx.notify();
    }
}

#[derive(Default)]
struct ThemeSelectWidget {
    sync_os_switch_state: SwitchStateHandle,
    open_theme_chooser_button_mouse_state: MouseStateHandle,
    open_theme_chooser_button_mouse_state_light: MouseStateHandle,
    open_theme_chooser_button_mouse_state_dark: MouseStateHandle,
}

impl ThemeSelectWidget {
    fn render_theme_option(
        &self,
        appearance: &Appearance,
        theme_kind: ThemeKind,
        theme_chooser_mode: ThemeChooserMode,
        state: MouseStateHandle,
        is_selected: bool,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let theme: WarpTheme = WarpConfig::as_ref(app).theme_config().theme(&theme_kind);
        let mode_ui_label = match theme_chooser_mode {
            ThemeChooserMode::SystemLight => "Light",
            ThemeChooserMode::SystemDark => "Dark",
            ThemeChooserMode::SystemAgnostic => "Current theme",
        };
        let mode_ui_label = super::lite_i18n::text(mode_ui_label);

        let option = ConstrainedBox::new(
            Hoverable::new(state, |hover_state| {
                let (border_color, border_width) = match hover_state.is_hovered() {
                    true => (theme.accent(), 1.0),
                    false => (theme.accent(), 0.0),
                };

                let mut container = Container::new(
                    Flex::row()
                        .with_child(
                            appearance
                                .ui_builder()
                                .span(mode_ui_label.to_owned())
                                .with_style(
                                    UiComponentStyles::default()
                                        .set_font_weight(Weight::Bold)
                                        .set_margin(Coords {
                                            top: 20.,
                                            bottom: 20.,
                                            left: 10.,
                                            right: 20.,
                                        }),
                                )
                                .build()
                                .finish(),
                        )
                        .with_child(theme::render_preview(
                            &theme,
                            appearance.monospace_font_family(),
                            Some(0.6),
                        ))
                        .with_child(
                            appearance
                                .ui_builder()
                                .span(super::lite_i18n::theme_label(&theme_kind))
                                .with_style(UiComponentStyles::default().set_margin(Coords {
                                    top: 20.,
                                    bottom: 20.,
                                    left: 20.,
                                    right: 10.,
                                }))
                                .build()
                                .finish(),
                        )
                        .finish(),
                )
                .with_border(Border::all(border_width).with_border_fill(border_color))
                .with_corner_radius(CornerRadius::with_all(Radius::Pixels(5.)))
                .with_padding_left(10. - border_width)
                .with_padding_top(5. - border_width)
                .with_padding_bottom(5. - border_width);

                if is_selected {
                    container = container
                        .with_background(internal_colors::fg_overlay_1(appearance.theme()));
                }
                container.finish()
            })
            .with_cursor(Cursor::PointingHand)
            .on_click(move |ctx, _, _| {
                ctx.dispatch_typed_action(WorkspaceAction::ShowThemeChooser(theme_chooser_mode));
            })
            .finish(),
        )
        .with_min_height(70.)
        .with_min_width(450.)
        .finish();
        #[cfg(feature = "integration_tests")]
        let option = warpui::elements::SavePosition::new(
            option,
            match theme_chooser_mode {
                ThemeChooserMode::SystemAgnostic => "appearance-theme-current",
                ThemeChooserMode::SystemLight => "appearance-theme-light",
                ThemeChooserMode::SystemDark => "appearance-theme-dark",
            },
        )
        .finish();
        option
    }
}

impl SettingsWidget for ThemeSelectWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "sync with os theme themes color colors customize"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let theme_settings = ThemeSettings::handle(app);
        let theme_picker = match respect_system_theme(theme_settings.as_ref(app)) {
            RespectSystemTheme::Off => self.render_theme_option(
                appearance,
                active_theme_kind(theme_settings.as_ref(app), app),
                ThemeChooserMode::SystemAgnostic,
                self.open_theme_chooser_button_mouse_state.clone(),
                true, // is selected
                app,
            ),
            RespectSystemTheme::On(SelectedSystemThemes { light, dark }) => Flex::column()
                .with_child(self.render_theme_option(
                    appearance,
                    light.clone(),
                    ThemeChooserMode::SystemLight,
                    self.open_theme_chooser_button_mouse_state_light.clone(),
                    app.system_theme() == SystemTheme::Light,
                    app,
                ))
                .with_child(self.render_theme_option(
                    appearance,
                    dark.clone(),
                    ThemeChooserMode::SystemDark,
                    self.open_theme_chooser_button_mouse_state_dark.clone(),
                    app.system_theme() == SystemTheme::Dark,
                    app,
                ))
                .finish(),
        };

        let mut content = Flex::column()
            .with_cross_axis_alignment(CrossAxisAlignment::Stretch)
            .with_child(render_body_item::<AppearancePageAction>(
                "Sync with OS".into(),
                None,
                ToggleState::Enabled,
                appearance,
                appearance
                    .ui_builder()
                    .switch(self.sync_os_switch_state.clone())
                    .check(matches!(
                        respect_system_theme(ThemeSettings::as_ref(app)),
                        RespectSystemTheme::On { .. }
                    ))
                    .build()
                    .on_click(move |ctx, _, _| {
                        ctx.dispatch_typed_action(AppearancePageAction::ToggleRespectSystemTheme);
                    })
                    .finish(),
                None,
            ));
        content.add_child(
            Container::new(theme_picker)
                .with_margin_top(12.)
                .with_margin_bottom(25.)
                .finish(),
        );
        content.finish()
    }
}

#[derive(Default)]
struct InputModeWidget {}

impl SettingsWidget for InputModeWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "input mode input position pinned top bottom classic waterfall reverse"
    }

    fn render(
        &self,
        view: &Self::View,
        appearance: &Appearance,
        _: &AppContext,
    ) -> Box<dyn Element> {
        render_dropdown_item(
            appearance,
            "Input position",
            None,
            None,
            None,
            &view.input_mode_dropdown,
        )
    }
}

#[derive(Default)]
struct DimInactivePanesWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for DimInactivePanesWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "dim inactive panes"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        render_body_item::<AppearancePageAction>(
            "Dim inactive panes".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*PaneSettings::as_ref(app).should_dim_inactive_panes)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::ToggleDimInactivePanes);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct FocusFollowsMouseWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for FocusFollowsMouseWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "focus follows mouse"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        render_body_item::<AppearancePageAction>(
            "Focus follows mouse".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*PaneSettings::as_ref(app).focus_panes_on_hover)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::ToggleFocusPaneOnHover);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct CompactModeWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for CompactModeWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "compact mode spacing padding"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let is_compact_mode = matches!(
            TerminalSettings::as_ref(app).spacing_mode.value(),
            SpacingMode::Compact
        );

        render_body_item::<AppearancePageAction>(
            "Compact mode".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(is_compact_mode)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::ToggleCompactMode);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct JumpToBottomOfBlockWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for JumpToBottomOfBlockWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "jump to bottom of block button"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let block_list_settings = BlockListSettings::as_ref(app);
        let enabled = block_list_settings
            .show_jump_to_bottom_of_block_button
            .value();
        render_body_item::<AppearancePageAction>(
            "Show Jump to Bottom of Block button".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*enabled)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(
                        AppearancePageAction::ToggleJumpToBottomOfBlockButton,
                    );
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct ShowBlockDividersWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for ShowBlockDividersWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "show block dividers"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let block_list_settings = BlockListSettings::as_ref(app);
        let enabled = block_list_settings.show_block_dividers.value();
        render_body_item::<AppearancePageAction>(
            "Show block dividers".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*enabled)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::ToggleShowBlockDividers);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct TerminalFontWidget {
    line_height_button_state: MouseStateHandle,
    fonts_checkbox_state: MouseStateHandle,
}

impl TerminalFontWidget {
    fn render_line_height_editor(
        &self,
        view: &AppearanceSettingsPageView,
        appearance: &Appearance,
        row: &mut Flex,
    ) {
        let mut line_height = Flex::column();
        line_height.add_child(
            appearance
                .ui_builder()
                .label(super::lite_i18n::label("Line height"))
                .with_style(UiComponentStyles {
                    margin: Some(Coords {
                        left: 12.,
                        ..Default::default()
                    }),
                    font_size: Some(CONTENT_FONT_SIZE),
                    ..Default::default()
                })
                .build()
                .finish(),
        );
        line_height.add_child(
            Container::new(
                Dismiss::new(
                    appearance
                        .ui_builder()
                        .text_input(view.line_height_editor.clone())
                        .with_style(UiComponentStyles {
                            width: Some(LINE_HEIGHT_INPUT_BOX_WIDTH),
                            padding: Some(Coords {
                                top: 7.,
                                bottom: 7.,
                                left: 12.,
                                right: 12.,
                            }),
                            margin: Some(Coords {
                                top: 2.,
                                left: 12.,
                                ..Default::default()
                            }),
                            background: Some(appearance.theme().surface_2().into()),
                            ..Default::default()
                        })
                        .build()
                        .finish(),
                )
                .on_dismiss(|ctx, _app| {
                    ctx.dispatch_typed_action(AppearancePageAction::SetLineHeight)
                })
                .finish(),
            )
            .with_padding_top(4.)
            .finish(),
        );
        line_height.add_child({
            let button = appearance
                .ui_builder()
                .reset_button(
                    ButtonVariant::Text,
                    self.line_height_button_state.clone(),
                    appearance.line_height_ratio() != DEFAULT_UI_LINE_HEIGHT_RATIO,
                    appearance
                        .theme()
                        .disabled_text_color(appearance.theme().surface_2())
                        .into(),
                )
                .with_style(UiComponentStyles {
                    padding: Some(Coords::default().bottom(HEADER_PADDING).top(4.)),
                    margin: Some(Coords {
                        top: 2.,
                        left: 8.,
                        ..Default::default()
                    }),
                    font_size: Some(appearance.ui_font_size() * 0.8),
                    ..Default::default()
                })
                .with_text_label(super::lite_i18n::label("Reset to default"));

            button
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::LineHeightEditorResetRatio);
                })
                .finish()
        });
        row.add_child(line_height.finish());
    }
}

impl SettingsWidget for TerminalFontWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "text terminal font family font size line height monospace"
    }

    fn render(
        &self,
        view: &Self::View,
        appearance: &Appearance,
        _: &AppContext,
    ) -> Box<dyn Element> {
        let mut terminal_font_row = Flex::row();

        // Terminal Font
        let mut terminal_font = Flex::column();
        terminal_font.add_child(render_body_item_label::<AppearancePageAction>(
            "Terminal font".to_string(),
            None,
            None,
            ToggleState::Enabled,
            appearance,
        ));

        terminal_font.add_child(
            Container::new(ChildView::new(&view.font_family_dropdown).finish())
                .with_margin_bottom(10.)
                .finish(),
        );
        terminal_font.add_child(
            Container::new(
                Flex::row()
                    .with_child(
                        Container::new(
                            appearance
                                .ui_builder()
                                .checkbox(self.fonts_checkbox_state.clone(), None)
                                .check(view.view_font_type == FontType::Any)
                                .build()
                                .on_click(move |ctx, _, _| {
                                    ctx.dispatch_typed_action(
                                        AppearancePageAction::ToggleAllAvailableFonts,
                                    )
                                })
                                .finish(),
                        )
                        .with_margin_left(-7.)
                        .finish(),
                    )
                    .with_child(
                        Shrinkable::new(
                            1.,
                            appearance
                                .ui_builder()
                                .span(super::lite_i18n::label("View all available system fonts"))
                                .build()
                                .with_margin_left(2.)
                                .finish(),
                        )
                        .finish(),
                    )
                    .with_cross_axis_alignment(CrossAxisAlignment::Center)
                    .finish(),
            )
            .with_margin_bottom(16.)
            .finish(),
        );

        terminal_font_row.add_child(Shrinkable::new(1., terminal_font.finish()).finish());

        // Font Weight
        let mut font_weight = Flex::column();
        font_weight.add_child(
            appearance
                .ui_builder()
                .label(super::lite_i18n::label("Font weight"))
                .with_style(UiComponentStyles {
                    font_size: Some(CONTENT_FONT_SIZE),
                    ..Default::default()
                })
                .build()
                .with_margin_left(12.)
                .finish(),
        );

        font_weight.add_child(
            Container::new(ChildView::new(&view.font_weight_dropdown).finish())
                .with_margin_left(12.)
                .finish(),
        );

        terminal_font_row.add_child(Container::new(font_weight.finish()).finish());

        // Font Size
        let mut font_size = Flex::column();
        font_size.add_child(
            appearance
                .ui_builder()
                .label(super::lite_i18n::label("Font size (px)"))
                .with_style(UiComponentStyles {
                    margin: Some(Coords {
                        left: 2.,
                        ..Default::default()
                    }),
                    font_size: Some(CONTENT_FONT_SIZE),
                    ..Default::default()
                })
                .build()
                .finish(),
        );
        font_size.add_child(
            Container::new(
                Dismiss::new(
                    appearance
                        .ui_builder()
                        .text_input(view.font_size_editor.clone())
                        .with_style(UiComponentStyles {
                            width: Some(FONT_SIZE_INPUT_BOX_WIDTH),
                            padding: Some(Coords {
                                top: 7.,
                                bottom: 7.,
                                left: 12.,
                                right: 12.,
                            }),
                            margin: Some(Coords {
                                top: 2.,
                                left: 2.,
                                ..Default::default()
                            }),
                            background: Some(appearance.theme().surface_2().into()),
                            ..Default::default()
                        })
                        .build()
                        .finish(),
                )
                .on_dismiss(|ctx, _app| {
                    ctx.dispatch_typed_action(AppearancePageAction::SetFontSize)
                })
                .finish(),
            )
            .with_padding_top(4.)
            .finish(),
        );
        terminal_font_row.add_child(
            Container::new(font_size.finish())
                .with_margin_left(12.)
                .finish(),
        );

        self.render_line_height_editor(view, appearance, &mut terminal_font_row);
        terminal_font_row.finish()
    }
}

struct CursorTypeWidget {
    radio_state: RadioButtonStateHandle,
    radio_buttons_states: Vec<MouseStateHandle>,
}

impl Default for CursorTypeWidget {
    fn default() -> Self {
        Self {
            radio_state: Default::default(),
            radio_buttons_states: all::<CursorDisplayType>()
                .map(|_| Default::default())
                .collect(),
        }
    }
}

impl SettingsWidget for CursorTypeWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "cursor shape cursor type block bar beam underline"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let settings = AppEditorSettings::as_ref(app);
        let cursor_display_type = &settings.cursor_display_type;
        let is_vim_mode_enabled = *settings.vim_mode.value();

        let cursor_display_types: Vec<CursorDisplayType> = all::<CursorDisplayType>().collect();

        render_body_item::<AppearancePageAction>(
            "Cursor type".into(),
            None,
            ToggleState::Enabled,
            appearance,
            match is_vim_mode_enabled {
                true => Flex::column()
                    .with_child(
                        appearance
                            .ui_builder()
                            .span(super::lite_i18n::label(
                                "Cursor type is disabled in Vim mode",
                            ))
                            .build()
                            .finish(),
                    )
                    .finish(),
                false => appearance
                    .ui_builder()
                    .radio_buttons(
                        self.radio_buttons_states.clone(),
                        cursor_display_types
                            .iter()
                            .map(|x| RadioButtonItem::text(super::lite_i18n::label(x.to_string())))
                            .collect(),
                        self.radio_state.clone(),
                        Some(cursor_display_type.value().to_index()),
                        appearance.ui_font_size(),
                        RadioButtonLayout::Row,
                    )
                    .on_change(Rc::new(move |ctx, _, index| {
                        if let Some(index) = index {
                            ctx.dispatch_typed_action(AppearancePageAction::SetCursorType(
                                CursorDisplayType::nth(index).expect("Cursor does not exist"),
                            ));
                        }
                    }))
                    .build()
                    .finish(),
            },
            None,
        )
    }
}

#[derive(Default)]
struct BlinkingCursorWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for BlinkingCursorWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "blinking cursor"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let settings = AppEditorSettings::as_ref(app);
        let cursor_blink = &settings.cursor_blink;
        render_body_item::<AppearancePageAction>(
            "Blinking cursor".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(cursor_blink.value() == &CursorBlink::Enabled)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::ToggleCursorBlink);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct TabCloseButtonPositionWidget {}

impl SettingsWidget for TabCloseButtonPositionWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "tab bar close button position left right"
    }

    fn render(
        &self,
        view: &Self::View,
        appearance: &Appearance,
        _: &AppContext,
    ) -> Box<dyn Element> {
        render_dropdown_item(
            appearance,
            "Tab close button position",
            None,
            None,
            None,
            &view.tab_close_button_position_dropdown,
        )
    }
}

#[derive(Default)]
struct TabIndicatorWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for TabIndicatorWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "tab indicator"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let tab_settings = TabSettings::as_ref(app);

        render_body_item::<AppearancePageAction>(
            "Show tab indicators".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*tab_settings.show_indicators)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::ToggleTabIndicators);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct PreserveActiveTabColorWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for PreserveActiveTabColorWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "tab color preserve new inherit active"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let tab_settings = TabSettings::as_ref(app);

        render_body_item::<AppearancePageAction>(
            "Preserve active tab color for new tabs".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*tab_settings.preserve_active_tab_color)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::TogglePreserveActiveTabColor);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct VerticalTabsWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for VerticalTabsWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "vertical tabs sidebar layout"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let tab_settings = TabSettings::as_ref(app);

        render_body_item::<AppearancePageAction>(
            "Use vertical tab layout".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*tab_settings.use_vertical_tabs)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(AppearancePageAction::ToggleVerticalTabs);
                })
                .finish(),
            None,
        )
    }
}

#[derive(Default)]
struct ShowVerticalTabPanelInRestoredWindowsWidget {
    switch_state: SwitchStateHandle,
}

impl SettingsWidget for ShowVerticalTabPanelInRestoredWindowsWidget {
    type View = AppearanceSettingsPageView;

    fn search_terms(&self) -> &str {
        "vertical tabs panel restore window session snapshot"
    }

    fn render(
        &self,
        _: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let tab_settings = TabSettings::as_ref(app);

        render_body_item::<AppearancePageAction>(
            "Show vertical tabs panel in restored windows".into(),
            None,
            ToggleState::Enabled,
            appearance,
            appearance
                .ui_builder()
                .switch(self.switch_state.clone())
                .check(*tab_settings.show_vertical_tab_panel_in_restored_windows)
                .build()
                .on_click(move |ctx, _, _| {
                    ctx.dispatch_typed_action(
                        AppearancePageAction::ToggleShowVerticalTabPanelInRestoredWindows,
                    );
                })
                .finish(),
            Some(
                "When enabled, reopening or restoring a window opens the vertical tabs panel even if it was closed when the window was last saved."
                    .to_string(),
            ),
        )
    }
}

impl SettingsPageMeta for AppearanceSettingsPageView {
    fn section() -> SettingsSection {
        SettingsSection::Appearance
    }

    fn should_render(&self, _ctx: &AppContext) -> bool {
        true
    }

    fn on_page_selected(&mut self, _: bool, ctx: &mut ViewContext<Self>) {
        self.refresh_rendering_dropdowns(ctx);
        ctx.notify();
    }

    fn update_filter(&mut self, query: &str, ctx: &mut ViewContext<Self>) -> MatchData {
        self.page.update_filter(query, ctx)
    }

    fn scroll_to_widget(&mut self, widget_id: &'static str) {
        self.page.scroll_to_widget(widget_id)
    }

    fn clear_highlighted_widget(&mut self) {
        self.page.clear_highlighted_widget();
    }
}

impl From<ViewHandle<AppearanceSettingsPageView>> for SettingsPageViewHandle {
    fn from(view_handle: ViewHandle<AppearanceSettingsPageView>) -> Self {
        SettingsPageViewHandle::Appearance(view_handle)
    }
}

#[cfg(test)]
#[path = "appearance_page_tests.rs"]
mod tests;

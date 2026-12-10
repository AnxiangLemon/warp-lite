use pathfinder_geometry::vector::vec2f;
use warp_core::ui::theme::Fill;
use warp_errors::report_error;
use warpui::elements::{
    Align, ChildAnchor, Container, MouseStateHandle, OffsetPositioning, ParentAnchor,
    ParentOffsetBounds, Stack,
};
use warpui::fonts::Weight;
use warpui::platform::Cursor;
use warpui::ui_components::button::ButtonVariant;
use warpui::ui_components::components::{Coords, UiComponent, UiComponentStyles};
use warpui::{
    AppContext, Element, Entity, EntityId, SingletonEntity, TypedActionView, View, ViewContext,
};

use crate::appearance::Appearance;
use crate::pane_group::PaneId;
use crate::ui_components::dialog::{Dialog, dialog_styles};

pub(super) fn init(app: &mut AppContext) {
    use warpui::keymap::FixedBinding;
    use warpui::keymap::macros::*;

    app.register_fixed_bindings([
        FixedBinding::new(
            "escape",
            CloseSessionConfirmationAction::Cancel,
            id!("CloseSessionConfirmation"),
        ),
        FixedBinding::new(
            "enter",
            CloseSessionConfirmationAction::CloseSession,
            id!("CloseSessionConfirmation"),
        ),
    ]);
}

#[derive(Copy, Clone)]
/// Describes the action which opened the close session confirmation dialog
pub enum OpenDialogSource {
    /// Close a specific pane
    ClosePane {
        pane_group_id: EntityId,
        pane_id: PaneId,
    },
}

pub struct CloseSessionConfirmationDialog {
    cancel_mouse_state: MouseStateHandle,
    confirm_mouse_state: MouseStateHandle,
    // Source will be None if dialog was never opened, since there is no reasonable default
    open_confirmation_source: Option<OpenDialogSource>,
}

#[allow(dead_code)]
impl CloseSessionConfirmationDialog {
    pub fn new() -> Self {
        Self {
            cancel_mouse_state: Default::default(),
            confirm_mouse_state: Default::default(),
            open_confirmation_source: None,
        }
    }
    pub fn set_open_confirmation_source(&mut self, source: OpenDialogSource) {
        self.open_confirmation_source = Some(source);
    }

    pub fn get_open_confirmation_source(&self) -> Option<OpenDialogSource> {
        self.open_confirmation_source
    }
}

impl Entity for CloseSessionConfirmationDialog {
    type Event = CloseSessionConfirmationEvent;
}

impl View for CloseSessionConfirmationDialog {
    fn ui_name() -> &'static str {
        "CloseSessionConfirmation"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let button_style = UiComponentStyles {
            font_size: Some(14.),
            font_weight: Some(Weight::Bold),
            width: Some(202.),
            height: Some(40.),
            ..Default::default()
        };

        let close_session_button = appearance
            .ui_builder()
            .button(ButtonVariant::Accent, self.confirm_mouse_state.clone())
            .with_centered_text_label("确认关闭".into())
            .with_style(button_style)
            .build()
            .with_cursor(Cursor::PointingHand)
            .on_click(move |ctx, _, _| {
                ctx.dispatch_typed_action(CloseSessionConfirmationAction::CloseSession)
            })
            .finish();

        let cancel_button = appearance
            .ui_builder()
            .button(ButtonVariant::Basic, self.cancel_mouse_state.clone())
            .with_centered_text_label("取消".into())
            .with_style(button_style)
            .build()
            .with_cursor(Cursor::PointingHand)
            .on_click(move |ctx, _, _| {
                ctx.dispatch_typed_action(CloseSessionConfirmationAction::Cancel)
            })
            .finish();

        #[cfg(feature = "integration_tests")]
        let close_session_button =
            warpui::elements::SavePosition::new(close_session_button, "close-session-confirm")
                .finish();
        #[cfg(feature = "integration_tests")]
        let cancel_button =
            warpui::elements::SavePosition::new(cancel_button, "close-session-cancel").finish();
        let dialog = Dialog::new(
            "关闭分屏？".into(),
            Some("关闭后会结束此分屏中的终端会话。".into()),
            UiComponentStyles {
                width: Some(460.),
                padding: Some(Coords::uniform(24.)),
                ..dialog_styles(appearance)
            },
        );
        let dialog = Container::new(
            dialog
                .with_bottom_row_child(cancel_button)
                .with_bottom_row_child(close_session_button)
                .build()
                .finish(),
        )
        .with_margin_top(35.)
        .finish();
        #[cfg(feature = "integration_tests")]
        let dialog = warpui::elements::SavePosition::new(dialog, "close-session-dialog").finish();

        // Stack needed so that dialog can get bounds information,
        // specifically to ensure no overlap with the window's traffic lights
        let mut stack = Stack::new();
        stack.add_positioned_child(
            dialog,
            OffsetPositioning::offset_from_parent(
                vec2f(0., 0.),
                ParentOffsetBounds::WindowByPosition,
                ParentAnchor::Center,
                ChildAnchor::Center,
            ),
        );

        // This blurs the background and makes it uninteractable
        Container::new(Align::new(stack.finish()).finish())
            .with_background_color(Fill::blur().into())
            .with_corner_radius(app.windows().window_corner_radius())
            .finish()
    }
}

pub enum CloseSessionConfirmationEvent {
    CloseSession {
        open_confirmation_source: OpenDialogSource,
    },
    Cancel,
}

#[derive(Debug)]
pub enum CloseSessionConfirmationAction {
    CloseSession,
    Cancel,
}

impl TypedActionView for CloseSessionConfirmationDialog {
    type Action = CloseSessionConfirmationAction;

    fn handle_action(
        &mut self,
        action: &CloseSessionConfirmationAction,
        ctx: &mut ViewContext<Self>,
    ) {
        match action {
            CloseSessionConfirmationAction::CloseSession => {
                let Some(open_confirmation_source) = self.open_confirmation_source.take() else {
                    // Should not be possible.
                    report_error!(
                        "Close session button pressed with no open confirmation dialog source"
                    );
                    return;
                };
                ctx.emit(CloseSessionConfirmationEvent::CloseSession {
                    open_confirmation_source,
                });
            }
            CloseSessionConfirmationAction::Cancel => {
                self.open_confirmation_source = None;
                ctx.emit(CloseSessionConfirmationEvent::Cancel);
            }
        }
    }
}

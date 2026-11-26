use settings::Setting as _;
use warp_core::ui::Icon;
use warp_errors::report_if_error;
use warpui::elements::{
    ChildView, ConstrainedBox, Container, CrossAxisAlignment, Flex, MainAxisAlignment,
    MainAxisSize, MouseStateHandle, ParentElement, Shrinkable, SizeConstraintCondition,
    SizeConstraintSwitch, Text,
};
use warpui::ui_components::components::UiComponent;
use warpui::{
    AppContext, Element, Entity, EventContext, SingletonEntity, TypedActionView, View, ViewContext,
    ViewHandle,
};

use super::inline_action_icons::icon_size;
use crate::Appearance;
use crate::ai::blocklist::view_util::error_color;
use crate::settings::{AISettings, AISettingsChangedEvent};
use crate::ui_components::blended_colors;
use crate::view_components::action_button::{ActionButton, ButtonSize, NakedTheme, PrimaryTheme};

#[derive(Clone, Debug)]
pub enum AwsBedrockCredentialsErrorAction {
    RunLoginCommand,
    Configure,
    ToggleAutoLogin,
}

#[derive(Clone, Debug)]
pub enum AwsBedrockCredentialsErrorEvent {
    RunLoginCommand,
    ConfigureLoginCommand,
}

pub struct AwsBedrockCredentialsErrorView {
    model_name: String,
    login_command: String,

    /// Whether auto-login was triggered, which shows a simpler "running command" message.
    auto_login_triggered: bool,

    // Run button
    run_button: ViewHandle<ActionButton>,

    // Configure button
    configure_button: ViewHandle<ActionButton>,

    // Auto-login checkbox
    auto_login_checkbox_handle: MouseStateHandle,
}

impl AwsBedrockCredentialsErrorView {
    pub fn new(
        model_name: String,
        login_command: String,
        auto_login_triggered: bool,
        ctx: &mut ViewContext<Self>,
    ) -> Self {
        // Run button
        let run_button = ctx.add_typed_action_view(|_ctx| {
            ActionButton::new("Refresh AWS Credentials", PrimaryTheme)
                .with_size(ButtonSize::InlineActionHeader)
                .on_click(|ctx| {
                    ctx.dispatch_typed_action(AwsBedrockCredentialsErrorAction::RunLoginCommand)
                })
        });

        // Configure button
        let configure_button = ctx.add_typed_action_view(|_ctx| {
            ActionButton::new("Configure", NakedTheme)
                .with_size(ButtonSize::InlineActionHeader)
                .on_click(|ctx| {
                    ctx.dispatch_typed_action(AwsBedrockCredentialsErrorAction::Configure)
                })
        });

        // Subscribe to AISettings changes to update checkbox state
        ctx.subscribe_to_model(&AISettings::handle(ctx), |_me, _, event, ctx| {});

        Self {
            model_name,
            login_command,
            auto_login_triggered,
            run_button,
            configure_button,
            auto_login_checkbox_handle: MouseStateHandle::default(),
        }
    }
}

impl Entity for AwsBedrockCredentialsErrorView {
    type Event = AwsBedrockCredentialsErrorEvent;
}

impl TypedActionView for AwsBedrockCredentialsErrorView {
    type Action = AwsBedrockCredentialsErrorAction;

    fn handle_action(&mut self, action: &Self::Action, ctx: &mut ViewContext<Self>) {
        match action {
            AwsBedrockCredentialsErrorAction::RunLoginCommand => {
                ctx.emit(AwsBedrockCredentialsErrorEvent::RunLoginCommand);
            }
            AwsBedrockCredentialsErrorAction::Configure => {
                ctx.emit(AwsBedrockCredentialsErrorEvent::ConfigureLoginCommand);
            }
            AwsBedrockCredentialsErrorAction::ToggleAutoLogin => {
                AISettings::handle(ctx).update(ctx, |settings, ctx| {});
                ctx.notify();
            }
        }
    }
}

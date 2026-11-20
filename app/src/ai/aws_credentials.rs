use ai::api_keys::{ApiKeyManager, AwsCredentialsState};
use futures::future::BoxFuture;
use warpui::{ModelContext, ModelHandle, SingletonEntity};

use crate::settings::{AISettings, AISettingsChangedEvent};
use crate::terminal::event::{AfterBlockCompletedEvent, BlockType, UserBlockCompleted};
use crate::terminal::model_events::{ModelEvent, ModelEventDispatcher};
use crate::workspaces::user_workspaces::{UserWorkspaces, UserWorkspacesEvent};

pub(crate) fn aws_role_session_name(run_id: &str) -> String {
    format!("Oz_Run_{run_id}")
}

/// Extension trait for `ApiKeyManager` to handle AWS credential refresh.
pub trait AwsCredentialRefresher {
    /// Registers a `ModelEventDispatcher` to listen for block completion events.
    /// When a user executes a command matching the AWS auth refresh command,
    /// this will automatically refresh AWS credentials.
    fn register_model_event_dispatcher(
        &mut self,
        model_events: &ModelHandle<ModelEventDispatcher>,
        ctx: &mut ModelContext<Self>,
    ) where
        Self: Sized;

    /// Sets up subscriptions to `UserWorkspaces` and `AISettings` to refresh AWS credentials
    /// when workspace settings or AWS Bedrock settings change.
    fn subscribe_to_settings_changes(&mut self, ctx: &mut ModelContext<Self>)
    where
        Self: Sized;
}

impl AwsCredentialRefresher for ApiKeyManager {
    fn register_model_event_dispatcher(
        &mut self,
        model_events: &ModelHandle<ModelEventDispatcher>,
        ctx: &mut ModelContext<Self>,
    ) {
        return;
        ctx.subscribe_to_model(model_events, |manager, _, event, ctx| {
            if let ModelEvent::AfterBlockCompleted(AfterBlockCompletedEvent {
                block_type: BlockType::User(UserBlockCompleted { command, .. }),
                ..
            }) = event
            {
                let auth_command = &AISettings::as_ref(ctx).aws_bedrock_auth_refresh_command;
                if command.trim().starts_with(auth_command.trim()) {
                    log::debug!("Detected AWS auth command completion, refreshing credentials");
                    drop(refresh_aws_credentials(manager, ctx));
                }
            }
        });
    }

    fn subscribe_to_settings_changes(&mut self, ctx: &mut ModelContext<Self>) {
        return;
        // Subscribe to UserWorkspaces events to refresh AWS credentials when workspace settings change
        // (this also initializes AWS credentials on app startup via TeamsChanged)
        ctx.subscribe_to_model(&UserWorkspaces::handle(ctx), |manager, _, event, ctx| {
            if matches!(
                event,
                UserWorkspacesEvent::UpdateWorkspaceSettingsSuccess
                    | UserWorkspacesEvent::TeamsChanged
            ) {
                drop(refresh_aws_credentials(manager, ctx));
            }
        });

        // Subscribe to AISettings changes to refresh AWS credentials when AWS Bedrock settings change
        ctx.subscribe_to_model(&AISettings::handle(ctx), |manager, _, event, ctx| {
            if matches!(
                event,
                AISettingsChangedEvent::AwsBedrockProfile { .. }
                    | AISettingsChangedEvent::AwsBedrockAuthRefreshCommand { .. }
                    | AISettingsChangedEvent::AwsBedrockCredentialsEnabled { .. }
            ) {
                drop(refresh_aws_credentials(manager, ctx));
            }
        });
    }
}

pub(crate) fn refresh_aws_credentials(
    manager: &mut ApiKeyManager,
    ctx: &mut ModelContext<ApiKeyManager>,
) -> BoxFuture<'static, Result<(), String>> {
    manager.set_aws_credentials_state(AwsCredentialsState::Disabled, ctx);
    Box::pin(async {
        Err("AWS credential refresh is unavailable because cloud services are disabled in this build"
            .to_owned())
    })
}

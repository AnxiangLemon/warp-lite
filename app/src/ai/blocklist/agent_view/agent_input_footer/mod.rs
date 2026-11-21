pub(super) mod chips;
pub mod editor;
mod environment_selector;
pub mod toolbar_item;

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use ai::document::{AIDocumentId, AIDocumentVersion};
use parking_lot::FairMutex;
use pathfinder_color::ColorU;
use pathfinder_geometry::vector::{Vector2F, vec2f};
use settings::ToggleableSetting;
use tokio::fs;
use toolbar_item::AgentToolbarItemKind;
use warp_cli::agent::Harness;
use warp_core::context_flag::ContextFlag;
use warp_core::ui::color::ContrastingColor;
use warp_core::ui::color::blend::Blend;
use warp_core::ui::color::contrast::MinimumAllowedContrast;
use warp_core::ui::theme::color::internal_colors;
use warp_core::ui::theme::{AnsiColorIdentifier, Fill};
use warp_errors::{report_error, report_if_error};
use warpui::r#async::SpawnedFutureHandle;
use warpui::elements::{
    ChildAnchor, ChildView, Clipped, ConstrainedBox, Container, CornerRadius, CrossAxisAlignment,
    DispatchEventResult, Element, Empty, EventHandler, Flex, MainAxisAlignment, MainAxisSize,
    OffsetPositioning, ParentAnchor, ParentElement, ParentOffsetBounds, Radius, Shrinkable, Stack,
    Wrap, WrapFill, WrapFillEntireRun,
};
use warpui::{
    AppContext, Entity, EntityId, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext,
    ViewHandle,
};

pub(crate) use self::environment_selector::EnvironmentSelector;
use crate::ai::blocklist::history_model::BlocklistAIHistoryModel;
use crate::ai::blocklist::prompt::prompt_alert::{PromptAlertEvent, PromptAlertView};
use crate::ai::harness_availability::HarnessAvailabilityModel;
use crate::appearance::Appearance;
use crate::context_chips::display_chip::{DisplayChip, DisplayChipConfig, PromptChipShellCommand};
use crate::context_chips::{self, ContextChipKind};
use crate::features::FeatureFlag;
use crate::send_telemetry_from_ctx;
use crate::server::telemetry::{
    PluginChipTelemetryAction, PluginChipTelemetryKind, TelemetryEvent,
};
use crate::settings::AISettings;
use crate::settings_view::SettingsSection;
use crate::terminal::cli_agent_sessions::CLIAgentSessionsModel;
use crate::terminal::cli_agent_sessions::plugin_manager::{
    CliAgentPluginManager, PluginInstallError, PluginModalKind, compare_versions,
    plugin_manager_for, plugin_manager_for_with_shell,
};
use crate::terminal::input::HandoffComposeState;
use crate::terminal::input::models::InlineModelSelectorTab;
use crate::terminal::local_shell::LocalShellState;
use crate::terminal::profile_model_selector::ProfileModelSelector;
use crate::terminal::session_settings::{SessionSettings, ToolbarChipSelection};
use crate::terminal::shared_session::SharedSessionStatus;
use crate::terminal::view::ambient_agent::{AmbientAgentViewModel, ModelSelector};
use crate::terminal::view::{AIQueryRouting, resolve_ai_query_routing};
use crate::terminal::{CLIAgent, ShellLaunchData, TerminalModel};
use crate::view_components::action_button::{ActionButton, ActionButtonTheme, ButtonSize};
use crate::view_components::{DismissibleToast, ToastLink};
use crate::workspace::{ToastStack, WorkspaceAction};

const CLOUD_MODE_V2_FOOTER_GAP: f32 = 4.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PluginChipKind {
    Install,
    Update,
}

impl From<PluginChipKind> for PluginChipTelemetryKind {
    fn from(kind: PluginChipKind) -> Self {
        match kind {
            PluginChipKind::Install => PluginChipTelemetryKind::Install,
            PluginChipKind::Update => PluginChipTelemetryKind::Update,
        }
    }
}

/// Builds a composite key for per-agent, per-host plugin chip dismissal.
/// Returns `"<agent_prefix>"` for local sessions or `"<agent_prefix>@<host>"` for remote.
fn plugin_chip_key(agent_prefix: &str, remote_host: &Option<String>) -> String {
    match remote_host {
        Some(host) => format!("{agent_prefix}@{host}"),
        None => agent_prefix.to_owned(),
    }
}

fn is_conversation_transcript_context(
    terminal_view_id: EntityId,
    terminal_model: &TerminalModel,
    app: &AppContext,
) -> bool {
    terminal_model.is_conversation_transcript_viewer()
        || BlocklistAIHistoryModel::as_ref(app)
            .active_conversation(terminal_view_id)
            .is_some_and(|conversation| {
                conversation.is_viewing_shared_session() || conversation.is_cli_agent_transcript()
            })
}

/// Footer control bar at the bottom of the agent input.
///
/// Renders in two modes:
/// - **Agent View mode** (default): model selector, NLD toggle, chips, etc.
/// - **CLI agent mode**: agent icon, image, mic, file explorer, view changes, rich input.
///
/// The mode is determined by reading `CLIAgentSessionsModel` at render time.
/// A single `ViewHandle<AgentInputFooter>` is shared between `Input` and
/// `UseAgentToolbar`, rendering the appropriate mode in each context.
pub struct AgentInputFooter {
    terminal_view_id: EntityId,
    #[allow(unused)]
    mic_button: ViewHandle<ActionButton>,
    nld_button: ViewHandle<ActionButton>,
    file_button: ViewHandle<ActionButton>,
    start_remote_control_button: ViewHandle<ActionButton>,
    stop_remote_control_button: ViewHandle<ActionButton>,
    context_window_button: ViewHandle<ActionButton>,
    /// Non-interactive indicators for a cloud follow-up pane: one shown when attached to a live
    /// remote VM, one when the next follow-up will start a new cloud VM. See
    /// [`AIQueryRouting`].
    live_session_indicator: ViewHandle<ActionButton>,
    new_cloud_vm_indicator: ViewHandle<ActionButton>,
    model_selector: ViewHandle<ProfileModelSelector>,
    environment_selector: Option<ViewHandle<EnvironmentSelector>>,
    handoff_environment_selector: ViewHandle<EnvironmentSelector>,
    prompt_alert: ViewHandle<PromptAlertView>,
    ambient_agent_view_model: Option<ModelHandle<AmbientAgentViewModel>>,
    handoff_compose_state: ModelHandle<HandoffComposeState>,
    left_display_chips: Vec<ViewHandle<DisplayChip>>,
    right_display_chips: Vec<ViewHandle<DisplayChip>>,
    // Separate set of display chips for the CLI agent footer.
    // Needed because the CLI footer chip selection can include chips not present in the agent view selection.
    cli_display_chips: Vec<ViewHandle<DisplayChip>>,
    display_chip_config: DisplayChipConfig,

    terminal_model: Arc<FairMutex<TerminalModel>>,

    // CLI agent-specific buttons (rendered when a CLI agent session is active).
    file_explorer_button: ViewHandle<ActionButton>,
    rich_input_button: ViewHandle<ActionButton>,
    settings_button: ViewHandle<ActionButton>,
    install_plugin_button: ViewHandle<ActionButton>,
    plugin_instructions_button: ViewHandle<ActionButton>,
    update_plugin_button: ViewHandle<ActionButton>,
    update_instructions_button: ViewHandle<ActionButton>,
    dismiss_plugin_chip_button: ViewHandle<ActionButton>,
    plugin_operation_in_progress: bool,
    /// When `true`, the install chip is allowed to render.
    /// Starts `false` and is set to `true` after a debounce timer fires,
    /// giving the plugin time to connect before we prompt installation.
    /// Reset to `false` when a listener connects.
    plugin_chip_ready: bool,

    // Fast-forward (auto-approve) toggle button shown in the agent view footer.
    fast_forward_button: ViewHandle<ActionButton>,

    // "Hand off to cloud" chip. Visibility is gated on native/local handoff
    // availability. Per-conversation eligibility is enforced by
    // `Workspace::start_local_to_cloud_handoff`.
    handoff_to_cloud_button: ViewHandle<ActionButton>,

    v2_model_selector: Option<ViewHandle<ModelSelector>>,

    /// Pending one-shot timer that refreshes the context-window button at the
    /// prompt-cache expiry instant so the notification dot appears while idle.
    prompt_cache_expiry_timer_handle: Option<SpawnedFutureHandle>,

    /// Whether the active conversation's prompt cache has expired. Drives the
    /// yellow notification dot on the context-window chip when the
    /// `PromptCacheExpiryWarning` flag is enabled.
    prompt_cache_expired: bool,
}

impl AgentInputFooter {
    fn should_render_cloud_mode_v2(&self, app: &AppContext) -> bool {
        FeatureFlag::CloudModeInputV2.is_enabled()
            && FeatureFlag::CloudMode.is_enabled()
            && self
                .ambient_agent_view_model
                .as_ref()
                .is_some_and(|ambient_agent_model| {
                    ambient_agent_model
                        .as_ref(app)
                        .is_configuring_ambient_agent()
                })
    }

    fn render_cloud_mode_v2_footer(&self, app: &AppContext) -> Box<dyn Element> {
        // `app` is only consumed under the `voice_input` cfg below; reference it here so the
        // parameter doesn't trip the unused-variable lint when the feature is disabled.
        let _ = app;

        let mut left = Flex::row()
            .with_main_axis_size(MainAxisSize::Min)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_spacing(CLOUD_MODE_V2_FOOTER_GAP);
        if let Some(environment_selector) = self.environment_selector.as_ref() {
            left = left.with_child(ChildView::new(environment_selector).finish());
        }

        let mut right = Flex::row()
            .with_main_axis_size(MainAxisSize::Min)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_spacing(CLOUD_MODE_V2_FOOTER_GAP);

        right = right.with_child(ChildView::new(&self.file_button).finish());

        if let Some(model_selector) = self.v2_model_selector.as_ref() {
            // Only show the model selector when the active harness has available models.
            // Some harnesses (e.g. Gemini) may not have any server-provided model options.
            let show_selector = self
                .ambient_agent_view_model
                .as_ref()
                .map(|m| m.as_ref(app).selected_harness())
                .is_none_or(|harness| match harness {
                    Harness::Oz | Harness::Unknown => true,
                    _ => HarnessAvailabilityModel::as_ref(app)
                        .models_for(harness)
                        .is_some_and(|models| !models.is_empty()),
                });
            if show_selector {
                right = right.with_child(ChildView::new(model_selector).finish());
            }
        }

        let content = Flex::row()
            .with_main_axis_size(MainAxisSize::Max)
            .with_main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_spacing(CLOUD_MODE_V2_FOOTER_GAP)
            .with_child(left.finish())
            .with_child(right.finish())
            .finish();

        Clipped::new(content).finish()
    }

    fn has_active_cli_agent_input_session(&self, app: &AppContext) -> bool {
        CLIAgentSessionsModel::as_ref(app).is_input_open(self.terminal_view_id)
    }

    fn cli_agent(&self, app: &AppContext) -> Option<CLIAgent> {
        CLIAgentSessionsModel::as_ref(app)
            .session(self.terminal_view_id)
            .map(|session| session.agent)
    }

    fn is_cli_agent_session_active(&self, app: &AppContext) -> bool {
        CLIAgentSessionsModel::as_ref(app)
            .session(self.terminal_view_id)
            .is_some()
    }

    fn select_cli_file(&mut self, ctx: &mut ViewContext<Self>) {
        let window_id = ctx.window_id();
        let view_id = ctx.view_id();
        let file_picker_config = warpui::platform::FilePickerConfiguration::new();

        ctx.open_file_picker(
            move |result, ctx| match result {
                Ok(paths) => {
                    if let Some(path) = paths.first() {
                        ctx.dispatch_typed_action_for_view(
                            window_id,
                            view_id,
                            &AgentInputFooterAction::InsertFilePath(path.clone()),
                        );
                    }
                }
                Err(err) => {
                    let window_id = ctx.window_id();
                    ToastStack::handle(ctx).update(ctx, |toast_stack, ctx| {
                        toast_stack.add_ephemeral_toast(
                            DismissibleToast::error(format!("{err}")),
                            window_id,
                            ctx,
                        );
                    });
                }
            },
            file_picker_config,
        );
    }

    /// Which plugin chip to show, if any.
    fn plugin_chip_kind(&self, app: &AppContext) -> Option<PluginChipKind> {
        {
            if self.plugin_operation_in_progress
                || self.terminal_model.lock().is_shared_ambient_agent_session()
                || !FeatureFlag::HOANotifications.is_enabled()
            {
                return None;
            }

            let ai_settings = AISettings::as_ref(app);
            if !*ai_settings.show_agent_notifications {
                return None;
            }

            let session = CLIAgentSessionsModel::as_ref(app).session(self.terminal_view_id)?;

            let manager = plugin_manager_for(session.agent)?;
            let min_version = manager.minimum_plugin_version();
            let chip_key = plugin_chip_key(session.agent.command_prefix(), &session.remote_host);
            // If a structured plugin is connected and this agent supports
            // version-based updates, check the reported version.
            if session.supports_rich_status() && manager.supports_update() {
                let needs_update = match &session.plugin_version {
                    // No version reported = pre-versioning plugin, definitely outdated.
                    None => true,
                    Some(v) => compare_versions(v, min_version).is_lt(),
                };
                if !needs_update {
                    return None;
                }
                // Check update chip dismissal.
                let dismissed_version = ai_settings.plugin_update_chip_dismissed_version(&chip_key);
                if !dismissed_version.is_empty()
                    && compare_versions(dismissed_version, min_version).is_ge()
                {
                    return None;
                }
                return Some(PluginChipKind::Update);
            }

            // For agents without auto-install, wait for the debounce timer
            // before showing the install chip.
            if !manager.can_auto_install() && !self.plugin_chip_ready {
                return None;
            }

            let install_chip_dismissed = ai_settings.is_plugin_install_chip_dismissed(&chip_key);

            // For remote sessions, we can't check the filesystem.
            if session.is_remote() {
                return (!install_chip_dismissed).then_some(PluginChipKind::Install);
            }

            if manager.is_installed() {
                // Installed but no listener yet. Check the on-disk version as a fallback
                // — the plugin may be too old to send structured events.
                if manager.needs_update() {
                    let dismissed_version =
                        ai_settings.plugin_update_chip_dismissed_version(&chip_key);
                    if !dismissed_version.is_empty()
                        && compare_versions(dismissed_version, min_version).is_ge()
                    {
                        return None;
                    }
                    return Some(PluginChipKind::Update);
                }
                // Up to date on disk — wait for the listener to connect.
                return None;
            }

            // Not installed locally.
            (!install_chip_dismissed).then_some(PluginChipKind::Install)
        }
    }

    /// Whether the chip should open the manual instructions modal instead of auto-operating.
    fn should_use_manual_mode(&self, app: &AppContext) -> bool {
        let sessions_model = CLIAgentSessionsModel::as_ref(app);
        let session = match sessions_model.session(self.terminal_view_id) {
            Some(s) => s,
            None => return false,
        };

        // Custom toolbar commands always use manual mode because the user's
        // binary may differ from the agent's standard CLI tool.
        if session.custom_command_prefix.is_some() {
            return true;
        }

        if let Some(manager) = plugin_manager_for(session.agent)
            && !manager.can_auto_install()
        {
            return true;
        }
        if session.is_remote() {
            return true;
        }
        // Docker sandbox sessions run inside a container; our auto-install
        // path operates on the host's shell config and would install the
        // plugin in the wrong place. Fall back to the manual-instructions
        // modal so the user can paste the install command into the sandbox
        // PTY and install inside the container.
        //
        // `ShellLaunchData` is only available on native builds; wasm builds
        // can't produce a `DockerSandbox` variant either way.
        {
            let shell_data = {
                let model = self.terminal_model.lock();
                model.active_shell_launch_data().cloned()
            };
            if matches!(shell_data, Some(ShellLaunchData::DockerSandbox { .. })) {
                return true;
            }
        }
        sessions_model.has_plugin_auto_failed(session.agent, &session.remote_host)
    }

    /// Records that the auto plugin operation could not start, shows an error toast,
    /// and re-renders so the chip switches to manual-instructions mode.
    fn record_plugin_auto_failure_and_notify(&mut self, ctx: &mut ViewContext<Self>) {
        if let Some(agent) = self.cli_agent(ctx) {
            let remote_host = CLIAgentSessionsModel::as_ref(ctx)
                .session(self.terminal_view_id)
                .and_then(|s| s.remote_host.clone());
            CLIAgentSessionsModel::handle(ctx).update(ctx, |model, _| {
                model.record_plugin_auto_failure(agent, remote_host);
            });
        }
        let window_id = ctx.window_id();
        ToastStack::handle(ctx).update(ctx, |toast_stack, ctx| {
            toast_stack.add_ephemeral_toast(
                DismissibleToast::error(
                    "Could not automatically install plugin. \
                     Please click the chip again for manual installation steps."
                        .to_owned(),
                ),
                window_id,
                ctx,
            );
        });
        ctx.notify();
    }

    /// Shared handler for both install and update plugin operations.
    /// `progress_toast` is shown while the operation runs; `success_toast` on success.
    fn handle_plugin_operation<F, Fut>(
        &mut self,
        progress_toast: &str,
        error_label: &str,
        success_toast: &str,
        operation_kind: PluginChipTelemetryKind,
        operation: F,
        ctx: &mut ViewContext<Self>,
    ) -> bool
    where
        F: FnOnce(Box<dyn CliAgentPluginManager>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<(), PluginInstallError>> + Send + 'static,
    {
        let Some(agent) = self.cli_agent(ctx) else {
            return false;
        };
        let shell_data = {
            let model = self.terminal_model.lock();
            model.active_shell_launch_data().cloned()
        };
        let (shell_path, shell_type) = match shell_data {
            Some(ShellLaunchData::Executable {
                executable_path,
                shell_type,
            })
            | Some(ShellLaunchData::MSYS2 {
                executable_path,
                shell_type,
            }) => (Some(executable_path), Some(shell_type)),
            // Shell not yet resolved (e.g. still bootstrapping).
            None => (None, None),
            // WSL is not supported for auto-install.
            Some(ShellLaunchData::WSL { .. }) => return false,
            // Auto-install isn't supported for Docker sandbox sessions — the
            // install would run against the *host's* shell config, not the
            // container's. `should_use_manual_mode` already routes sandbox
            // sessions to the manual-instructions modal, so this arm is a
            // defensive fallthrough; users can still install the plugin by
            // pasting the command into the sandbox PTY themselves.
            //
            // TODO(advait): Add native auto-install support for sandboxes,
            // e.g. by routing the install through the session's in-band
            // executor so it runs inside the container and targets the
            // container's shell / package layout. A common use case will be
            // running a 3p harness (e.g. Claude Code) inside a sandbox and
            // needing the Warp plugin to integrate with it.
            Some(ShellLaunchData::DockerSandbox { .. }) => return false,
        };

        // Await the interactive PATH so nvm-installed tools like `claude`
        // are on PATH, matching how LSP operations capture the PATH.
        let path_future = LocalShellState::handle(ctx).update(ctx, |shell_state, ctx| {
            shell_state.get_interactive_path_env_var(ctx)
        });

        self.plugin_operation_in_progress = true;
        ctx.notify();

        let window_id = ctx.window_id();
        let toast_id = "cli-agent-plugin-operation".to_owned();

        ToastStack::handle(ctx).update(ctx, |toast_stack, ctx| {
            toast_stack.add_persistent_toast(
                DismissibleToast::default(progress_toast.to_owned())
                    .with_object_id(toast_id.clone()),
                window_id,
                ctx,
            );
        });

        let toast_id_for_callback = toast_id.clone();
        let error_label = error_label.to_owned();
        let success_toast = success_toast.to_owned();
        ctx.spawn(
            async move {
                let path_env_var = path_future.await;
                let Some(manager) =
                    plugin_manager_for_with_shell(agent, shell_path, shell_type, path_env_var)
                else {
                    return Err((
                        PluginInstallError {
                            message: "No plugin manager available".to_owned(),
                            log: String::new(),
                        },
                        None,
                    ));
                };

                match operation(manager).await {
                    Ok(()) => Ok(()),
                    Err(err) => {
                        let log_path = write_install_log(agent, &err).await;
                        Err((err, log_path))
                    }
                }
            },
            move |me, result, ctx| {
                me.plugin_operation_in_progress = false;

                if result.is_ok() {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentPluginOperationSucceeded {
                            cli_agent: agent.into(),
                            operation: operation_kind,
                        },
                        ctx
                    );
                    ctx.emit(AgentInputFooterEvent::PluginInstalled(agent));
                } else {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentPluginOperationFailed {
                            cli_agent: agent.into(),
                            operation: operation_kind,
                        },
                        ctx
                    );
                }

                ToastStack::handle(ctx).update(ctx, |toast_stack, ctx| {
                    let toast = match result {
                        Ok(()) => DismissibleToast::success(success_toast.clone()),
                        Err((err, log_path)) => {
                            let remote_host = CLIAgentSessionsModel::as_ref(ctx)
                                .session(me.terminal_view_id)
                                .and_then(|s| s.remote_host.clone());
                            CLIAgentSessionsModel::handle(ctx).update(ctx, |model, _| {
                                model.record_plugin_auto_failure(agent, remote_host);
                            });
                            log::error!("Failed plugin operation log: {}", err.log);
                            report_error!(
                                anyhow::anyhow!("{err}").context("Failed plugin operation"),
                                extra: { "agent" => ?agent }
                            );
                            let mut toast =
                                DismissibleToast::error(format!("{error_label}: {err}"));
                            if let Some(log_path) = log_path {
                                toast = toast.with_link(
                                    ToastLink::new("See logs for details".to_owned())
                                        .with_onclick_action(WorkspaceAction::OpenFilePath {
                                            path: log_path,
                                        }),
                                );
                            }
                            toast
                        }
                    };
                    toast_stack.add_ephemeral_toast(
                        toast.with_object_id(toast_id_for_callback),
                        window_id,
                        ctx,
                    );
                });
                ctx.notify();
            },
        );
        true
    }

    fn handle_install_plugin(&mut self, ctx: &mut ViewContext<Self>) -> bool {
        let success_msg = self
            .cli_agent(ctx)
            .and_then(plugin_manager_for)
            .map(|m| m.install_success_message())
            .unwrap_or("Warp plugin installed. Please restart the session to activate.");
        self.handle_plugin_operation(
            "Installing Warp plugin...",
            "Failed to install Warp plugin",
            success_msg,
            PluginChipTelemetryKind::Install,
            |manager| async move { manager.install().await },
            ctx,
        )
    }

    fn handle_update_plugin(&mut self, ctx: &mut ViewContext<Self>) -> bool {
        let success_msg = self
            .cli_agent(ctx)
            .and_then(plugin_manager_for)
            .map(|m| m.update_success_message())
            .unwrap_or("Warp plugin updated. Please restart the session to activate.");
        self.handle_plugin_operation(
            "Updating Warp plugin...",
            "Failed to update Warp plugin",
            success_msg,
            PluginChipTelemetryKind::Update,
            |manager| async move { manager.update().await },
            ctx,
        )
    }

    fn cli_display_chip(
        &self,
        chip_kind: ContextChipKind,
        app: &AppContext,
    ) -> Option<Box<dyn Element>> {
        self.cli_display_chips
            .iter()
            .find(|chip| chip.as_ref(app).chip_kind() == &chip_kind)
            .filter(|chip| chip.as_ref(app).should_render(app))
            .map(|chip| ChildView::new(chip).finish())
    }

    fn render_cli_toolbar_item(
        &self,
        item: &AgentToolbarItemKind,
        shared_status: &SharedSessionStatus,
        is_conversation_transcript_context: bool,
        app: &AppContext,
    ) -> Option<Box<dyn Element>> {
        if !item.available_in().is_available_for_cli()
            || !item.available_to_session_viewer(shared_status, false)
        {
            return None;
        }

        // Hide ShareSession for shared ambient (cloud) agent sessions —
        // it doesn't make sense to offer remote-control when already
        // viewing a cloud agent's shared session.
        if matches!(item, AgentToolbarItemKind::ShareSession)
            && (is_conversation_transcript_context
                || self.terminal_model.lock().is_shared_ambient_agent_session())
        {
            return None;
        }

        match item {
            AgentToolbarItemKind::ContextChip(chip_kind) => {
                self.cli_display_chip(chip_kind.clone(), app)
            }
            AgentToolbarItemKind::FileExplorer => {
                Some(ChildView::new(&self.file_explorer_button).finish())
            }
            AgentToolbarItemKind::RichInput => FeatureFlag::CLIAgentRichInput
                .is_enabled()
                .then(|| ChildView::new(&self.rich_input_button).finish()),
            AgentToolbarItemKind::FileAttach => Some(ChildView::new(&self.file_button).finish()),
            AgentToolbarItemKind::VoiceInput => None,
            AgentToolbarItemKind::ShareSession => {
                if is_conversation_transcript_context {
                    return None;
                }
                let enabled = FeatureFlag::CreatingSharedSessions.is_enabled()
                    && FeatureFlag::HOARemoteControl.is_enabled()
                    && ContextFlag::CreateSharedSession.is_enabled();
                if !enabled {
                    return None;
                }

                let button = if shared_status.is_sharer() {
                    &self.stop_remote_control_button
                } else {
                    &self.start_remote_control_button
                };
                Some(ChildView::new(button).finish())
            }
            AgentToolbarItemKind::Settings => Some(ChildView::new(&self.settings_button).finish()),
            // Handled by the available_in() guard above; included for exhaustiveness.
            AgentToolbarItemKind::ModelSelector
            | AgentToolbarItemKind::NLDToggle
            | AgentToolbarItemKind::ContextWindowUsage
            | AgentToolbarItemKind::FastForwardToggle
            | AgentToolbarItemKind::HandoffToCloud => None,
        }
    }

    fn render_cli_mode_footer(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let cli_icon_size = ButtonSize::AgentInputButton.icon_size(appearance, app);

        // Extract everything we need from the terminal model up front and drop
        // the lock before calling into helpers like `should_use_manual_mode`
        // and `render_cli_toolbar_item`, which may re-lock the same model and
        // would deadlock since the lock is non-reentrant.
        let (background_color, shared_status, is_conversation_transcript_context) = {
            let terminal_model = self.terminal_model.lock();
            let background_color = if terminal_model.is_alt_screen_active() {
                terminal_model
                    .alt_screen()
                    .inferred_bg_color()
                    .unwrap_or_else(|| appearance.theme().surface_1().into_solid())
            } else {
                appearance.theme().surface_1().into_solid()
            };
            let shared_status = terminal_model.shared_session_status().clone();
            let is_conversation_transcript_context =
                is_conversation_transcript_context(self.terminal_view_id, &terminal_model, app);
            (
                background_color,
                shared_status,
                is_conversation_transcript_context,
            )
        };

        let session_settings = SessionSettings::as_ref(app);
        let left_items = session_settings
            .cli_agent_footer_chip_selection
            .left_items();
        let right_items = session_settings
            .cli_agent_footer_chip_selection
            .right_items();

        let mut left_buttons = Wrap::row()
            .with_main_axis_size(MainAxisSize::Min)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_main_axis_alignment(MainAxisAlignment::Start)
            .with_run_spacing(4.)
            .with_spacing(4.);

        // CLI agent brand icon is always rendered (not configurable).
        if let Some(agent) = self.cli_agent(app)
            && let Some(icon) = agent.icon()
        {
            let icon_color = agent
                .brand_color()
                .map(|c| c.on_background(background_color, MinimumAllowedContrast::NonText))
                .unwrap_or_else(|| appearance.theme().foreground().into_solid());
            left_buttons.add_child(
                Container::new(
                    ConstrainedBox::new(icon.to_warpui_icon(Fill::Solid(icon_color)).finish())
                        .with_width(cli_icon_size)
                        .with_height(cli_icon_size)
                        .finish(),
                )
                .with_padding_right(8.)
                .finish(),
            );
        }

        if let Some(chip_kind) = self.plugin_chip_kind(app) {
            let manual = self.should_use_manual_mode(app);
            let chip = match (chip_kind, manual) {
                (PluginChipKind::Install, false) => {
                    ChildView::new(&self.install_plugin_button).finish()
                }
                (PluginChipKind::Install, true) => {
                    ChildView::new(&self.plugin_instructions_button).finish()
                }
                (PluginChipKind::Update, false) => {
                    ChildView::new(&self.update_plugin_button).finish()
                }
                (PluginChipKind::Update, true) => {
                    ChildView::new(&self.update_instructions_button).finish()
                }
            };
            let chip_with_dismiss = Flex::row()
                .with_cross_axis_alignment(CrossAxisAlignment::Center)
                .with_child(chip)
                .with_child(ChildView::new(&self.dismiss_plugin_chip_button).finish())
                .finish();
            left_buttons.add_child(chip_with_dismiss);
        }

        for item in &left_items {
            if let Some(element) = self.render_cli_toolbar_item(
                item,
                &shared_status,
                is_conversation_transcript_context,
                app,
            ) {
                left_buttons.add_child(element);
            }
        }

        let mut right_buttons = Flex::row()
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_main_axis_size(MainAxisSize::Min)
            .with_spacing(4.);

        for item in &right_items {
            if let Some(element) = self.render_cli_toolbar_item(
                item,
                &shared_status,
                is_conversation_transcript_context,
                app,
            ) {
                right_buttons.add_child(element);
            }
        }

        let content = Wrap::row()
            .with_main_axis_size(MainAxisSize::Max)
            .with_main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_child(WrapFillEntireRun::new(left_buttons.finish()).finish())
            .with_child(WrapFill::new(0., right_buttons.finish()).finish())
            .with_run_spacing(context_chips::spacing::UDI_ROW_RUN_SPACING)
            .finish();
        let content = EventHandler::new(content)
            .on_right_mouse_down(|ctx, _, position| {
                ctx.dispatch_typed_action(AgentInputFooterAction::ShowContextMenu { position });
                DispatchEventResult::StopPropagation
            })
            .finish();

        Container::new(content).with_vertical_padding(4.).finish()
    }

    // ── CLI agent voice input (self-contained, bypasses editor) ──────

    fn render_toolbar_item(
        &self,
        item: &AgentToolbarItemKind,
        shared_status: &SharedSessionStatus,
        is_cloud_context: bool,
        is_conversation_transcript_context: bool,
        app: &AppContext,
    ) -> Option<Box<dyn Element>> {
        let is_cloud_mode = FeatureFlag::CloudModeImageContext.is_enabled()
            && self
                .ambient_agent_view_model
                .as_ref()
                .is_some_and(|ambient_agent_model| {
                    ambient_agent_model.as_ref(app).is_ambient_agent()
                });
        if !item.available_in().is_available_for_agent_view()
            || !item.available_to_session_viewer(shared_status, is_cloud_mode)
        {
            return None;
        }

        if self.handoff_compose_state.as_ref(app).is_active()
            && !item.is_available_during_handoff_compose()
        {
            return None;
        }

        match item {
            AgentToolbarItemKind::ContextChip(chip_kind) => {
                let chips = match SessionSettings::as_ref(app)
                    .agent_footer_chip_selection
                    .left_chips()
                    .contains(chip_kind)
                {
                    true => &self.left_display_chips,
                    false => &self.right_display_chips,
                };
                chips
                    .iter()
                    .find(|chip| chip.as_ref(app).chip_kind() == chip_kind)
                    .filter(|chip| chip.as_ref(app).should_render(app))
                    .map(|chip| ChildView::new(chip).finish())
            }
            AgentToolbarItemKind::ModelSelector => {
                let show = FeatureFlag::ProfilesDesignRevamp.is_enabled()
                    || *SessionSettings::as_ref(app).show_model_selectors_in_prompt;
                show.then(|| ChildView::new(&self.model_selector).finish())
            }
            AgentToolbarItemKind::NLDToggle => Some(ChildView::new(&self.nld_button).finish()),
            AgentToolbarItemKind::VoiceInput => None,
            AgentToolbarItemKind::FileAttach => Some(ChildView::new(&self.file_button).finish()),
            AgentToolbarItemKind::ContextWindowUsage => {
                let has_conversation = FeatureFlag::ContextWindowUsageV2.is_enabled()
                    && BlocklistAIHistoryModel::as_ref(app)
                        .active_conversation(self.terminal_view_id)
                        .is_some();
                has_conversation.then(|| {
                    let chip = ChildView::new(&self.context_window_button).finish();
                    if !self.prompt_cache_expired {
                        return chip;
                    }

                    let appearance = Appearance::as_ref(app);
                    let dot = Container::new(
                        ConstrainedBox::new(Empty::new().finish())
                            .with_width(6.)
                            .with_height(6.)
                            .finish(),
                    )
                    .with_corner_radius(CornerRadius::with_all(Radius::Percentage(50.)))
                    .with_background(Fill::Solid(
                        AnsiColorIdentifier::Yellow
                            .to_ansi_color(&appearance.theme().terminal_colors().normal)
                            .into(),
                    ))
                    .finish();

                    let mut stack = Stack::new();
                    stack.add_child(chip);
                    stack.add_positioned_overlay_child(
                        dot,
                        OffsetPositioning::offset_from_parent(
                            vec2f(3., -3.),
                            ParentOffsetBounds::WindowByPosition,
                            ParentAnchor::TopRight,
                            ChildAnchor::TopRight,
                        ),
                    );
                    stack.finish()
                })
            }
            AgentToolbarItemKind::ShareSession => {
                if is_conversation_transcript_context {
                    return None;
                }
                let enabled = FeatureFlag::CreatingSharedSessions.is_enabled()
                    && FeatureFlag::HOARemoteControl.is_enabled()
                    && ContextFlag::CreateSharedSession.is_enabled();
                if !enabled {
                    return None;
                }
                let button = if shared_status.is_sharer() {
                    &self.stop_remote_control_button
                } else {
                    &self.start_remote_control_button
                };
                Some(ChildView::new(button).finish())
            }
            AgentToolbarItemKind::FastForwardToggle => FeatureFlag::FastForwardAutoexecuteButton
                .is_enabled()
                .then(|| ChildView::new(&self.fast_forward_button).finish()),
            AgentToolbarItemKind::HandoffToCloud => {
                if !AISettings::as_ref(app).is_cloud_handoff_enabled(app) || is_cloud_context {
                    return None;
                }

                Some(ChildView::new(&self.handoff_to_cloud_button).finish())
            }
            // Handled by the available_in() guard above; included for exhaustiveness.
            AgentToolbarItemKind::FileExplorer
            | AgentToolbarItemKind::RichInput
            | AgentToolbarItemKind::Settings => None,
        }
    }

    #[cfg(test)]
    pub fn displayed_chip_kinds(
        &self,
        app: &AppContext,
    ) -> (
        Vec<crate::context_chips::ContextChipKind>,
        Vec<crate::context_chips::ContextChipKind>,
    ) {
        let collect_chip_kinds = |chips: &[ViewHandle<DisplayChip>]| {
            chips
                .iter()
                .map(|chip| chip.as_ref(app).chip_kind().clone())
                .collect()
        };

        (
            collect_chip_kinds(&self.left_display_chips),
            collect_chip_kinds(&self.right_display_chips),
        )
    }

    #[cfg(test)]
    pub fn cli_display_chip_kinds(
        &self,
        app: &AppContext,
    ) -> Vec<crate::context_chips::ContextChipKind> {
        self.cli_display_chips
            .iter()
            .map(|chip| chip.as_ref(app).chip_kind().clone())
            .collect()
    }
}

impl View for AgentInputFooter {
    fn ui_name() -> &'static str {
        "AgentViewFooter"
    }

    fn render(&self, app: &warpui::AppContext) -> Box<dyn warpui::Element> {
        if self.should_render_cloud_mode_v2(app) {
            return self.render_cloud_mode_v2_footer(app);
        }
        // When a CLI agent session is active, render the CLI agent toolbar instead.
        if self.is_cli_agent_session_active(app) {
            return self.render_cli_mode_footer(app);
        }

        let session_settings = SessionSettings::as_ref(app);
        let left_items = session_settings.agent_footer_chip_selection.left_items();
        let right_items = session_settings.agent_footer_chip_selection.right_items();

        let mut left_buttons = Wrap::row()
            .with_main_axis_size(MainAxisSize::Min)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_main_axis_alignment(MainAxisAlignment::Start)
            .with_run_spacing(4.)
            .with_spacing(4.);

        let is_ambient_agent = FeatureFlag::CloudMode.is_enabled()
            && self
                .ambient_agent_view_model
                .as_ref()
                .is_some_and(|ambient_agent_model| {
                    ambient_agent_model.as_ref(app).is_ambient_agent()
                });
        if is_ambient_agent {
            if let Some(environment_selector) = self.environment_selector.as_ref() {
                left_buttons =
                    left_buttons.with_child(ChildView::new(environment_selector).finish());
            }
        } else if self.handoff_compose_state.as_ref(app).is_active() {
            left_buttons = left_buttons
                .with_child(ChildView::new(&self.handoff_environment_selector).finish());
        }

        let terminal_model = self.terminal_model.lock();
        let shared_status = terminal_model.shared_session_status();
        let is_cloud_context = super::is_in_cloud_context(&terminal_model);
        let is_conversation_transcript_context =
            is_conversation_transcript_context(self.terminal_view_id, &terminal_model, app);

        // Indicate whether the next follow-up continues on the live remote VM or starts a new one.
        // The new-cloud-VM chip uses a yellow icon; the live-session chip uses the default color.
        match resolve_ai_query_routing(
            self.terminal_view_id,
            self.ambient_agent_view_model.as_ref(),
            &terminal_model,
            app,
        ) {
            AIQueryRouting::LiveRemoteVm {
                ambient_agent_task_id: Some(_),
                ..
            } => {
                left_buttons.add_child(ChildView::new(&self.live_session_indicator).finish());
            }
            AIQueryRouting::NewCloudVm { .. } => {
                left_buttons.add_child(ChildView::new(&self.new_cloud_vm_indicator).finish());
            }
            // Shared *local* session viewers (no ambient task) and non-live panes show no indicator.
            AIQueryRouting::LiveRemoteVm {
                ambient_agent_task_id: None,
                ..
            }
            | AIQueryRouting::UnconnectedReadOnly
            | AIQueryRouting::Local => {}
        }

        for item in &left_items {
            if let Some(element) = self.render_toolbar_item(
                item,
                shared_status,
                is_cloud_context,
                is_conversation_transcript_context,
                app,
            ) {
                left_buttons.add_child(element);
            }
        }

        let mut right_buttons = Flex::row()
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_main_axis_size(MainAxisSize::Min)
            .with_spacing(4.);

        let has_prompt_alert = !self.prompt_alert.as_ref(app).is_no_alert();
        if has_prompt_alert {
            right_buttons.add_child(
                Shrinkable::new(
                    1.,
                    Clipped::new(ChildView::new(&self.prompt_alert).finish()).finish(),
                )
                .finish(),
            );
        } else {
            for item in &right_items {
                if let Some(element) = self.render_toolbar_item(
                    item,
                    shared_status,
                    is_cloud_context,
                    is_conversation_transcript_context,
                    app,
                ) {
                    right_buttons.add_child(element);
                }
            }
        }

        let content = Wrap::row()
            .with_main_axis_size(MainAxisSize::Max)
            .with_main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_child(WrapFill::new(0., left_buttons.finish()).finish())
            .with_child(WrapFill::new(0., right_buttons.finish()).finish())
            .with_run_spacing(context_chips::spacing::UDI_ROW_RUN_SPACING)
            .finish();
        let content = EventHandler::new(content)
            .on_right_mouse_down(|ctx, _, position| {
                ctx.dispatch_typed_action(AgentInputFooterAction::ShowContextMenu { position });
                DispatchEventResult::StopPropagation
            })
            .finish();

        let mut container = Container::new(content).with_padding_bottom(8.0);
        if !has_prompt_alert {
            container = container.with_padding_right(16.);
        }

        container.finish()
    }
}

#[derive(Debug, Clone)]
pub enum AgentInputFooterAction {
    SelectFile,
    InsertFilePath(String),
    ToggleCodeReview,
    ToggleFileExplorer,
    ToggleRichInput,
    ToggleAutodetectionSetting,
    InstallPlugin,
    UpdatePlugin,
    OpenPluginInstallInstructionsPane,
    OpenPluginUpdateInstructionsPane,
    DismissPluginChip,
    StartRemoteControl,
    StopRemoteControl,
    OpenCodingAgentSettings,
    /// User clicked the "Hand off to cloud" footer chip. The terminal `Input`
    /// subscriber decides whether to dispatch the immediate empty-prompt
    /// handoff or enter `&` compose mode based on the current input state.
    HandoffChipClicked,
    ShowContextMenu {
        position: Vector2F,
    },
}

impl TypedActionView for AgentInputFooter {
    type Action = AgentInputFooterAction;

    fn handle_action(&mut self, action: &Self::Action, ctx: &mut warpui::ViewContext<Self>) {
        match action {
            AgentInputFooterAction::SelectFile => {
                // Fork based on CLI agent session: in CLI mode, open a file
                // picker and insert/write the path; in normal mode, use the
                // standard AI file attachment flow.
                if self.is_cli_agent_session_active(ctx) {
                    self.select_cli_file(ctx);
                } else {
                    ctx.emit(AgentInputFooterEvent::SelectFile);
                }
            }
            AgentInputFooterAction::InsertFilePath(path) => {
                if let Some(agent) = self.cli_agent(ctx) {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentToolbarImageAttached {
                            cli_agent: agent.into(),
                        },
                        ctx
                    );
                }
                let path_with_space = format!("{path} ");
                if self.has_active_cli_agent_input_session(ctx) {
                    ctx.emit(AgentInputFooterEvent::InsertIntoCLIRichInput(
                        path_with_space,
                    ));
                } else {
                    ctx.emit(AgentInputFooterEvent::WriteToPty(path_with_space));
                }
            }
            AgentInputFooterAction::ToggleCodeReview => {
                if let Some(agent) = self.cli_agent(ctx) {
                    ctx.emit(AgentInputFooterEvent::ToggleCodeReviewPane(agent));
                }
            }
            AgentInputFooterAction::ToggleFileExplorer => {
                if let Some(agent) = self.cli_agent(ctx) {
                    ctx.emit(AgentInputFooterEvent::ToggleFileExplorer(agent));
                }
            }
            AgentInputFooterAction::ToggleRichInput => {
                if self.has_active_cli_agent_input_session(ctx) {
                    ctx.emit(AgentInputFooterEvent::HideRichInput);
                } else {
                    ctx.emit(AgentInputFooterEvent::OpenRichInput);
                }
            }
            AgentInputFooterAction::ToggleAutodetectionSetting => {
                let ai_settings = AISettings::handle(ctx);
                ai_settings.update(ctx, |settings, ctx| {
                    report_if_error!(
                        settings
                            .ai_autodetection_enabled_internal
                            .toggle_and_save_value(ctx)
                    );
                });
            }
            AgentInputFooterAction::InstallPlugin => {
                if let Some(agent) = self.cli_agent(ctx) {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentPluginChipClicked {
                            cli_agent: agent.into(),
                            action: PluginChipTelemetryAction::Install,
                        },
                        ctx
                    );
                }
                if !self.handle_install_plugin(ctx) {
                    self.record_plugin_auto_failure_and_notify(ctx);
                }
            }
            AgentInputFooterAction::UpdatePlugin => {
                if let Some(agent) = self.cli_agent(ctx) {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentPluginChipClicked {
                            cli_agent: agent.into(),
                            action: PluginChipTelemetryAction::Update,
                        },
                        ctx
                    );
                }
                if !self.handle_update_plugin(ctx) {
                    self.record_plugin_auto_failure_and_notify(ctx);
                }
            }
            AgentInputFooterAction::OpenPluginInstallInstructionsPane => {
                if let Some(agent) = self.cli_agent(ctx) {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentPluginChipClicked {
                            cli_agent: agent.into(),
                            action: PluginChipTelemetryAction::InstallInstructions,
                        },
                        ctx
                    );
                    ctx.emit(AgentInputFooterEvent::OpenPluginInstructionsPane(
                        agent,
                        PluginModalKind::Install,
                    ));
                }
            }
            AgentInputFooterAction::OpenPluginUpdateInstructionsPane => {
                if let Some(agent) = self.cli_agent(ctx) {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentPluginChipClicked {
                            cli_agent: agent.into(),
                            action: PluginChipTelemetryAction::UpdateInstructions,
                        },
                        ctx
                    );
                    ctx.emit(AgentInputFooterEvent::OpenPluginInstructionsPane(
                        agent,
                        PluginModalKind::Update,
                    ));
                }
            }
            AgentInputFooterAction::DismissPluginChip => {
                let chip_kind = self.plugin_chip_kind(ctx);
                let is_update = matches!(chip_kind, Some(PluginChipKind::Update));
                if let Some(agent) = self.cli_agent(ctx)
                    && let Some(kind) = chip_kind
                {
                    send_telemetry_from_ctx!(
                        TelemetryEvent::CLIAgentPluginChipDismissed {
                            cli_agent: agent.into(),
                            chip_kind: kind.into(),
                        },
                        ctx
                    );
                }
                let session = CLIAgentSessionsModel::as_ref(ctx)
                    .session(self.terminal_view_id)
                    .cloned();
                if let Some(session) = session {
                    let chip_key =
                        plugin_chip_key(session.agent.command_prefix(), &session.remote_host);
                    if is_update {
                        if let Some(manager) = plugin_manager_for(session.agent) {
                            let version = manager.minimum_plugin_version().to_owned();
                            AISettings::handle(ctx).update(ctx, |settings, ctx| {
                                settings.dismiss_plugin_update_chip(&chip_key, version, ctx);
                            });
                        }
                    } else {
                        AISettings::handle(ctx).update(ctx, |settings, ctx| {
                            settings.dismiss_plugin_install_chip(&chip_key, ctx);
                        });
                    }
                }
                ctx.notify();
            }
            AgentInputFooterAction::StartRemoteControl => {
                ctx.emit(AgentInputFooterEvent::StartRemoteControl);
            }
            AgentInputFooterAction::StopRemoteControl => {
                ctx.emit(AgentInputFooterEvent::StopRemoteControl);
            }
            AgentInputFooterAction::OpenCodingAgentSettings => {
                ctx.dispatch_typed_action_deferred(WorkspaceAction::ScrollToSettingsWidget {
                    page: SettingsSection::ThirdPartyCLIAgents,
                    widget_id: crate::settings_view::cli_agent_settings_widget_id(),
                });
            }
            AgentInputFooterAction::HandoffChipClicked => {
                if FeatureFlag::OzHandoff.is_enabled()
                    && FeatureFlag::HandoffLocalCloud.is_enabled()
                    && true
                {
                    // The terminal `Input` subscriber decides what to do with
                    // the chip click — auto-handoff when the input buffer is
                    // empty and the source conversation has content, or `&`
                    // compose mode otherwise (preserving any in-flight prompt).
                    ctx.emit(AgentInputFooterEvent::HandoffChipClicked);
                }
            }
            AgentInputFooterAction::ShowContextMenu { position } => {
                ctx.emit(AgentInputFooterEvent::ShowContextMenu {
                    position: *position,
                });
            }
        }
    }
}

pub enum AgentInputFooterEvent {
    SelectFile,
    WriteToPty(String),
    /// Insert text into the CLI agent's PTY input using its paste strategy.
    InsertIntoCLIPty(String),
    /// Insert text into the CLI agent rich input.
    InsertIntoCLIRichInput(String),
    ToggleCodeReviewPane(CLIAgent),
    ToggleFileExplorer(CLIAgent),
    StartRemoteControl,
    StopRemoteControl,
    OpenRichInput,
    HideRichInput,
    ToggledChipMenu {
        open: bool,
    },
    TryExecuteChipCommand(PromptChipShellCommand),
    PromptAlert(PromptAlertEvent),
    ModelSelectorOpened,
    ModelSelectorClosed,
    EnvironmentSelectorClosed,
    ToggleInlineModelSelector {
        initial_tab: InlineModelSelectorTab,
    },
    OpenSettings(SettingsSection),
    OpenCodeReview,
    OpenAIDocument {
        document_id: AIDocumentId,
        document_version: AIDocumentVersion,
    },
    ShowContextMenu {
        position: Vector2F,
    },
    OpenEnvironmentManagementPane,
    PluginInstalled(CLIAgent),
    OpenPluginInstructionsPane(CLIAgent, PluginModalKind),
    /// Local-to-cloud handoff chip clicked. The terminal `Input` subscriber
    /// either dispatches the immediate empty-prompt handoff (empty buffer +
    /// source conversation with content) or activates `&` compose mode
    /// (preserving any in-flight prompt).
    HandoffChipClicked,
}

impl Entity for AgentInputFooter {
    type Event = AgentInputFooterEvent;
}

pub(crate) struct AgentInputButtonTheme;

impl ActionButtonTheme for AgentInputButtonTheme {
    fn background(&self, hovered: bool, appearance: &Appearance) -> Option<Fill> {
        // Solid surface fills keep the button readable even when its parent
        // isn't `theme.background()` (for example, over an alt-screen CLI agent).
        let theme = appearance.theme();
        Some(if hovered {
            theme.surface_2()
        } else {
            theme.surface_1()
        })
    }

    fn text_color(
        &self,
        _hovered: bool,
        background: Option<Fill>,
        appearance: &Appearance,
    ) -> ColorU {
        // If a caller overrides `background()` with a translucent fill, blend
        // it over `surface_1` so text contrast is computed against the actual
        // rendered color rather than the raw overlay.
        let base_bg = appearance.theme().surface_1();
        let effective_bg = background
            .map(|overlay| base_bg.blend(&overlay))
            .unwrap_or(base_bg);

        appearance.theme().sub_text_color(effective_bg).into_solid()
    }

    fn border(&self, appearance: &Appearance) -> Option<ColorU> {
        Some(internal_colors::neutral_3(appearance.theme()))
    }

    fn should_opt_out_of_contrast_adjustment(&self) -> bool {
        true
    }

    fn font_properties(&self) -> Option<warpui::fonts::Properties> {
        if crate::features::FeatureFlag::CloudModeInputV2.is_enabled() {
            Some(warpui::fonts::Properties {
                weight: warpui::fonts::Weight::Semibold,
                ..Default::default()
            })
        } else {
            None
        }
    }
}

/// Writes the detailed plugin installation log to a temp file.
/// Returns the log file path on success, or `None` if writing failed.
async fn write_install_log(agent: CLIAgent, err: &PluginInstallError) -> Option<PathBuf> {
    let log_path = env::temp_dir().join("warp-plugin-install.log");
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    let contents = format!(
        "Warp plugin installation — {agent:?}\n\
         {now}\n\
         \n\
         {log}",
        log = err.log,
    );
    fs::write(&log_path, contents).await.ok()?;
    Some(log_path)
}

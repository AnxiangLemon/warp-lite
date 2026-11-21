mod cloud_mode_v2_view;
mod data_source;
mod mixer;
mod search_item;
pub(super) mod view;

use ai::skills::SkillReference;
pub use cloud_mode_v2_view::{CloudModeV2SlashCommandView, Section as CloudModeV2Section};
pub use data_source::*;
pub use mixer::{SlashCommandMixer, build_slash_command_mixer, slash_command_query};
pub use view::{CloseReason, InlineSlashCommandView, SlashCommandsEvent};
use warp_cli::agent::Harness;
use warp_core::send_telemetry_from_ctx;
use warpui::{AppContext, SingletonEntity};

use crate::TelemetryEvent;
use crate::ai::agent_conversations_model::AgentConversationsModel;
use crate::ai::blocklist::BlocklistAIHistoryModel;
use crate::cloud_object::model::persistence::CloudModel;
use crate::search::slash_command_menu::static_commands::{SlashCommandKind, commands};
use crate::search::slash_command_menu::{SlashCommandId, StaticCommand};
use crate::server::ids::SyncId;
use crate::server::telemetry::{AgentModeAutoDetectionSettingOrigin, SlashCommandAcceptedDetails};
use crate::terminal::input::inline_menu::{InlineMenuAction, InlineMenuType};
use crate::terminal::session_types::AIConversationId;
use crate::workflows::command_parser::compute_workflow_display_data;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptSlashCommandOrSavedPrompt {
    SlashCommand {
        id: SlashCommandId,
    },
    SavedPrompt {
        id: SyncId,
    },
    /// A skill selected from browse or search. Contains name (for display/insertion) and path/bundled_skill_id (for execution).
    Skill {
        reference: SkillReference,
        name: String,
    },
}
impl InlineMenuAction for AcceptSlashCommandOrSavedPrompt {
    const MENU_TYPE: InlineMenuType = InlineMenuType::SlashCommands;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlashCommandSelectionBehavior {
    InsertCommandText(String),
    Execute,
}

/// Shared menu-selection policy for static slash commands.
///
/// GUI and TUI both first decide whether accepting a menu row should insert the
/// slash command text for further argument entry, or execute the command
/// immediately. Surface-specific execution remains in `Input::execute_slash_command`
/// for GUI and in `TuiTerminalSessionView::execute_tui_slash_command` for TUI.
pub fn slash_command_selection_behavior(command: &StaticCommand) -> SlashCommandSelectionBehavior {
    if command
        .argument
        .as_ref()
        .is_some_and(|argument| !argument.should_execute_on_selection)
    {
        SlashCommandSelectionBehavior::InsertCommandText(format!("{} ", command.name))
    } else {
        SlashCommandSelectionBehavior::Execute
    }
}

/// Whether an already-open slash command menu should close after the input becomes an exact
/// static-command or skill match.
///
/// This preserves the GUI's existing behavior: exact input stays visible while multiple prior
/// results remain, but a unique match or the start of argument entry closes the menu.
pub fn should_close_slash_command_menu_for_exact_match(
    result_count: usize,
    argument_started: bool,
) -> bool {
    result_count < 2 || argument_started
}

/// Records a static slash command accepted from either the GUI or TUI surface.
pub fn record_static_slash_command_accepted(
    command_name: &str,
    is_in_agent_view: bool,
    ctx: &mut AppContext,
) {
    send_telemetry_from_ctx!(
        TelemetryEvent::SlashCommandAccepted {
            command_details: SlashCommandAcceptedDetails::StaticCommand {
                command_name: command_name.to_owned(),
            },
            is_in_agent_view,
        },
        ctx
    );
}

/// Records an input auto-detection setting toggle triggered from a TUI slash
/// command (`/natural-language-detection`).
///
/// Mirrors the `SettingsPage` and `Banner` origins used by the GUI toggle paths,
/// but reports the toggle as originating from a TUI slash command.
pub fn record_autodetection_toggle_from_slash_command(
    is_autodetection_enabled: bool,
    ctx: &mut AppContext,
) {
    send_telemetry_from_ctx!(
        TelemetryEvent::AgentModeToggleAutoDetectionSetting {
            is_autodetection_enabled,
            origin: AgentModeAutoDetectionSettingOrigin::SlashCommand,
        },
        ctx
    );
}

/// Records a saved prompt accepted from either the GUI or TUI slash menu.
pub fn record_saved_prompt_accepted(is_in_agent_view: bool, ctx: &mut AppContext) {
    send_telemetry_from_ctx!(
        TelemetryEvent::SlashCommandAccepted {
            command_details: SlashCommandAcceptedDetails::SavedPrompt,
            is_in_agent_view,
        },
        ctx
    );
}

pub fn saved_prompt_text_for_id(id: &SyncId, ctx: &AppContext) -> Option<String> {
    let workflow = CloudModel::as_ref(ctx).get_workflow(id)?;
    workflow.model().data.is_agent_mode_workflow().then(|| {
        compute_workflow_display_data(&workflow.model().data).command_with_replaced_arguments
    })
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SlashCommandTrigger {
    Input { cmd_or_ctrl_enter: bool },
    Keybinding,
}

impl SlashCommandTrigger {
    pub fn input() -> Self {
        Self::Input {
            cmd_or_ctrl_enter: false,
        }
    }

    pub fn is_keybinding(&self) -> bool {
        matches!(self, Self::Keybinding)
    }
}

/// Whether executing the static slash `command` submits its text to the conversation as an AI
/// prompt (handled downstream like a normal user query) rather than performing an immediate
/// local action.
///
/// This is the single source of truth for the "reiterated as a prompt vs handled immediately"
/// distinction: only `/compact`, `/plan`, and `/orchestrate` are sent as prompts (mirroring the
/// `command_that_just_sends_ai_request_with_prefix` arm in [`Input::execute_slash_command`]).
/// Every other slash command emits an immediate action (forking, switching model, opening a
/// menu, etc.), so callers gating prompt queuing or shared-session forwarding should treat those
/// as "run now".
pub fn slash_command_is_submitted_as_prompt(command: &StaticCommand) -> bool {
    matches!(
        command.kind,
        SlashCommandKind::Compact | SlashCommandKind::Plan | SlashCommandKind::Orchestrate
    )
}

/// Returns true when the conversation with `conversation_id` is associated with an Oz
/// `AmbientAgentTask`. Callers deciding between `/fork` and `/continue-locally` should also
/// check the same `CLOUD_AGENT` context that gates `/continue-locally`.
pub(crate) fn conversation_is_cloud_oz_for_slash_command(
    conversation_id: AIConversationId,
    ctx: &AppContext,
) -> bool {
    let history = BlocklistAIHistoryModel::as_ref(ctx);
    let Some(conversation) = history.conversation(&conversation_id) else {
        return false;
    };
    let Some(task_id) = conversation.task_id() else {
        return false;
    };

    let Some(task) = AgentConversationsModel::as_ref(ctx).get_task_data(&task_id) else {
        // Permissive: not yet fetched. Matches the data-source default so the command isn't
        // wrongly blocked while the task fetch is in flight.
        return true;
    };

    match task
        .agent_config_snapshot
        .as_ref()
        .and_then(|s| s.harness.as_ref())
    {
        Some(config) => config.harness_type == Harness::Oz,
        None => true,
    }
}

/// Tooltip and slash command name for the fork button, returned as a unit so
/// callers rendering the button and callers inserting the command always agree.
pub(crate) struct ForkButtonAction {
    pub tooltip: &'static str,
    pub command_name: &'static str,
}

/// Returns the tooltip and slash command for the fork button given an optional
/// conversation ID. Uses `/continue-locally` for Oz conversations when `/fork`
/// is unavailable in the current cloud-agent context, and `/fork` otherwise.
pub(crate) fn fork_button_action(
    conversation_id: Option<AIConversationId>,
    is_cloud_agent_context: bool,
    ctx: &AppContext,
) -> ForkButtonAction {
    if is_cloud_agent_context
        && conversation_id.is_some_and(|id| conversation_is_cloud_oz_for_slash_command(id, ctx))
    {
        ForkButtonAction {
            tooltip: "Continue locally",
            command_name: commands::CONTINUE_LOCALLY.name,
        }
    } else {
        ForkButtonAction {
            tooltip: "Fork conversation",
            command_name: commands::FORK.name,
        }
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

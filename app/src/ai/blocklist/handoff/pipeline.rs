//! Shared preparation and execution pipeline for local-to-cloud handoff.
//!
//! Frontends call [`prepare_handoff`] while they still have synchronous access
//! to the source terminal and conversation models. Preparation enforces source
//! guardrails, captures the data needed for a cloud launch or failure
//! restoration, cancels an active local response, and returns an owned
//! [`PendingHandoff`].
//!
//! The frontend may retain that pending value while the user edits its model or
//! environment selection. Passing it to [`execute_handoff`] ends that editing
//! phase. Execution revalidates mutable global state, then returns an owned
//! future that performs the server conversation fork, invokes the frontend's
//! destination-materialization callback, uploads the workspace snapshot, and
//! spawns exactly one cloud run. No app or view context is held across awaits.
//!
//! [`HandoffCommitOutcome`] separates pre-execution rejection from failures
//! after external work begins and from successful run creation. Snapshot upload
//! errors are recorded in the outcome but deliberately degrade to a spawn
//! without workspace state.

use std::collections::HashSet;

use warp_util::standardized_path::StandardizedPath;
use warpui::{AppContext, EntityId, ModelHandle, SingletonEntity};

use super::PendingCloudLaunch;
use super::snapshot::SnapshotUploadTarget;
use crate::ai::agent::CancellationReason;
use crate::ai::agent::conversation::{AIConversation, AIConversationId};
use crate::ai::ambient_agents::telemetry::{HandoffEntryPoint, HandoffSurface};
use crate::ai::blocklist::{
    BlocklistAIContextModel, BlocklistAIController, BlocklistAIHistoryModel, PendingAttachment,
};
use crate::ai::llms::{LLMId, LLMPreferences};
use crate::server::ids::SyncId;
use crate::server::server_api::ai::{AgentConfigSnapshot, AttachmentInput};

/// Frontend-resolved source state consumed by [`prepare_handoff`].
///
/// This input keeps UI discovery outside the shared pipeline: the caller
/// supplies the relevant terminal/model handles, current working directory,
/// snapshot execution target, launch payload, and policy facts. Preparation
/// consumes these values synchronously and returns a frontend-neutral
/// [`PendingHandoff`].
pub struct HandoffPrepareInput {
    terminal_surface_id: EntityId,
    expected_conversation_id: Option<AIConversationId>,
    source_conversation_id: Option<Option<AIConversationId>>,
    history: ModelHandle<BlocklistAIHistoryModel>,
    controller: ModelHandle<BlocklistAIController>,
    context: ModelHandle<BlocklistAIContextModel>,
    current_working_directory: Option<String>,
    snapshot_target: SnapshotUploadTarget,
    has_long_running_command: bool,
    launch: Option<PendingCloudLaunch>,
    transfer_pending_attachments: bool,
    environment_id: Option<SyncId>,
    environment_required: bool,
    entry_point: HandoffEntryPoint,
    surface: HandoffSurface,
    cancellation_reason: CancellationReason,
    require_in_progress_source: bool,
}

impl HandoffPrepareInput {
    #[allow(dead_code)]
    pub fn with_environment_required(mut self, environment_required: bool) -> Self {
        self.environment_required = environment_required;
        self
    }
}

/// Source-input state that can be restored after handoff fails.
///
/// The value is owned by [`PendingHandoff`] until an outcome transfers it to
/// the frontend. It can be taken only once so two failure paths cannot restore
/// duplicate prompt or attachment state.
#[derive(Clone)]
pub struct HandoffRestoration {
    pub prompt: String,
    pub attachments: Vec<PendingAttachment>,
    pub environment_id: Option<SyncId>,
}

/// Fully prepared, editable handoff state between preparation and execution.
///
/// [`prepare_handoff`] owns construction so source policy and captured data
/// cannot diverge between frontends. While a frontend retains this value, it
/// may update the selected environment or model. [`execute_handoff`] then
/// consumes it, revalidates those selections, and runs the async stages.
pub struct PendingHandoff {
    source_conversation: Option<AIConversation>,
    source_conversation_active: bool,
    source_paths: Vec<StandardizedPath>,
    source_token: Option<String>,
    title: Option<String>,
    prompt: String,
    request_attachments: Vec<AttachmentInput>,
    restoration: Option<HandoffRestoration>,
    selected_environment_id: Option<SyncId>,
    environment_required: bool,
    environment_selection_is_explicit: bool,
    valid_environment_ids: HashSet<SyncId>,
    selected_model_id: String,
    model_selection_is_explicit: bool,
    model_is_cloud_runnable: bool,
    config: AgentConfigSnapshot,
    snapshot_target: SnapshotUploadTarget,
    snapshot_disabled: bool,
    orchestration_handoff: Option<bool>,
}

impl PendingHandoff {
    /// Applies an environment selection to the final agent configuration.
    ///
    /// Once a frontend records an explicit user selection, later implicit
    /// defaults cannot replace it.
    #[allow(dead_code)]
    pub fn set_environment_id(&mut self, environment_id: Option<SyncId>, is_explicit: bool) {
        if !is_explicit && self.environment_selection_is_explicit {
            return;
        }
        self.selected_environment_id = environment_id;
        self.environment_selection_is_explicit |= is_explicit;
        self.config.environment_id = environment_id.map(|id| id.to_string());
    }

    /// Applies a model selection and records whether it is cloud-runnable.
    ///
    /// Once a frontend records an explicit user selection, later implicit
    /// defaults cannot replace it.
    #[allow(dead_code)]
    pub fn set_model_id(&mut self, model_id: String, is_explicit: bool, ctx: &AppContext) {
        if !is_explicit && self.model_selection_is_explicit {
            return;
        }
        let preferences = LLMPreferences::as_ref(ctx);
        let model_id = if is_explicit {
            model_id
        } else {
            preferences.cloud_runnable_oz_model_id_or_fallback(&LLMId::from(model_id.as_str()))
        };

        self.model_is_cloud_runnable =
            preferences.is_cloud_runnable_oz_model_id(&LLMId::from(model_id.as_str()));
        self.selected_model_id = model_id.clone();
        self.model_selection_is_explicit |= is_explicit;
        self.config.model_id = Some(model_id);
    }
}

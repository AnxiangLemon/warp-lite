use std::collections::HashSet;

use warpui::{AppContext, Entity, EntityId, ModelContext, SingletonEntity, ViewHandle, WindowId};

use super::{AutoCloudHandoffTrigger, Workspace, WorkspaceRegistry};
use crate::BlocklistAIHistoryModel;
use crate::ai::active_agent_views_model::{ActiveAgentViewsModel, ConversationOrTaskId};
use crate::ai::agent::conversation::{AIConversation, AIConversationId};
use crate::ai::blocklist::orchestration_topology::has_local_orchestrated_children;
use crate::ai::llms::LLMPreferences;
use crate::settings::AISettings;
use crate::terminal::view::TerminalView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutoCloudHandoffSkipReason {
    EmptyConversation,
    NotInProgress,
    MissingServerConversationToken,
    SharedSessionViewer,
    CloudHandoffUnavailable,
    ModelNotCloudRunnable,
    OrchestratorWithLocalChildren,
    AlreadyAttempted,
    NoFocusedConversation,
    TerminalNotFound { terminal_view_id: EntityId },
    CloudPane,
    LongRunningCommand,
    ConversationNotLoaded { conversation_id: AIConversationId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AutoCloudHandoffEligibility {
    pub(crate) is_empty: bool,
    pub(crate) is_in_progress: bool,
    pub(crate) has_server_conversation_token: bool,
    pub(crate) is_viewing_shared_session: bool,
    pub(crate) can_handoff_to_cloud: bool,
    pub(crate) already_attempted: bool,
    /// True when the focused conversation is an orchestrator with at least one
    /// active local child agent. Handing such a session off to the cloud would
    /// fork only the parent and orphan its local children, so we skip it.
    pub(crate) has_local_orchestrated_children: bool,
    /// True when the pane's active Agent Mode model can't run in a Warp cloud
    /// (Oz) agent (e.g. a custom-endpoint/BYOK model or local custom router).
    /// Handing off would silently swap the run onto a different model, so we
    /// skip instead.
    pub(crate) active_model_not_cloud_runnable: bool,
}

impl AutoCloudHandoffEligibility {
    pub(crate) fn from_conversation(
        conversation: &AIConversation,
        can_handoff_to_cloud: bool,
        already_attempted: bool,
        has_local_orchestrated_children: bool,
        active_model_not_cloud_runnable: bool,
    ) -> Self {
        Self {
            is_empty: conversation.is_empty(),
            is_in_progress: conversation.status().is_in_progress(),
            has_server_conversation_token: conversation.server_conversation_token().is_some(),
            is_viewing_shared_session: conversation.is_viewing_shared_session(),
            can_handoff_to_cloud,
            already_attempted,
            has_local_orchestrated_children,
            active_model_not_cloud_runnable,
        }
    }

    pub(crate) fn skip_reason(self) -> Option<AutoCloudHandoffSkipReason> {
        if self.already_attempted {
            return Some(AutoCloudHandoffSkipReason::AlreadyAttempted);
        }
        if self.is_viewing_shared_session {
            return Some(AutoCloudHandoffSkipReason::SharedSessionViewer);
        }
        if self.is_empty {
            return Some(AutoCloudHandoffSkipReason::EmptyConversation);
        }
        if !self.is_in_progress {
            return Some(AutoCloudHandoffSkipReason::NotInProgress);
        }
        if self.has_local_orchestrated_children {
            return Some(AutoCloudHandoffSkipReason::OrchestratorWithLocalChildren);
        }
        if !self.has_server_conversation_token {
            return Some(AutoCloudHandoffSkipReason::MissingServerConversationToken);
        }
        if !self.can_handoff_to_cloud {
            return Some(AutoCloudHandoffSkipReason::CloudHandoffUnavailable);
        }
        if self.active_model_not_cloud_runnable {
            return Some(AutoCloudHandoffSkipReason::ModelNotCloudRunnable);
        }
        None
    }
}

pub(crate) struct AutoCloudHandoffRequest {
    workspace: ViewHandle<Workspace>,
    terminal_view_id: EntityId,
    conversation_id: AIConversationId,
    trigger: AutoCloudHandoffTrigger,
}

/// A focused local agent conversation that passed every auto-handoff
/// precondition, resolved to the views needed to dispatch the handoff.
struct AutoCloudHandoffCandidate {
    window_id: WindowId,
    workspace: ViewHandle<Workspace>,
    terminal_view_id: EntityId,
    conversation_id: AIConversationId,
}

impl AutoCloudHandoffRequest {}
pub(crate) struct AutoCloudHandoffController {
    attempted_conversation_ids: HashSet<AIConversationId>,
    /// Set at sleep time when an eligible in-progress local agent run would have
    /// been handed off but `auto_handoff_on_sleep_enabled` is off. Consumed on
    /// wake to surface the discoverability modal.
    pending_sleep_prompt: bool,
    /// True between `CpuWillSleep` and `CpuWasAwakened`. Used to decide whether
    /// a handoff success toast can be shown right away or must wait for wake.
    is_system_sleeping: bool,
    /// Window of an automatic handoff that succeeded while the system was
    /// sleeping. Consumed on wake to show the success toast once the user can
    /// actually see it.
    pending_success_toast_window: Option<WindowId>,
}

impl AutoCloudHandoffController {
    fn trigger(&mut self, trigger: AutoCloudHandoffTrigger, ctx: &mut ModelContext<Self>) {
        if !Self::is_trigger_enabled(trigger, ctx) {
            log::info!(
                "auto handoff: skipping {trigger:?} trigger, auto-handoff-on-sleep is disabled"
            );
            return;
        }
        match self.evaluate_handoff_candidate(ctx) {
            Ok(candidate) => self.dispatch_handoff(candidate, trigger, ctx),
            Err(reason) => log::info!("auto handoff: skipping {trigger:?} trigger: {reason:?}"),
        }
    }

    /// Resolves the focused local agent conversation and checks every
    /// precondition shared by automatic handoff and the sleep discoverability
    /// prompt. Returns the resolved candidate, or the first reason it must be
    /// skipped.
    fn evaluate_handoff_candidate(
        &self,
        ctx: &ModelContext<Self>,
    ) -> Result<AutoCloudHandoffCandidate, AutoCloudHandoffSkipReason> {
        let Some((terminal_view_id, conversation_id)) = Self::last_focused_local_conversation(ctx)
        else {
            return Err(AutoCloudHandoffSkipReason::NoFocusedConversation);
        };

        let Some((window_id, workspace, terminal_view)) =
            Self::find_workspace_and_terminal(terminal_view_id, ctx)
        else {
            return Err(AutoCloudHandoffSkipReason::TerminalNotFound { terminal_view_id });
        };

        if terminal_view
            .as_ref(ctx)
            .ambient_agent_view_model()
            .is_some()
        {
            return Err(AutoCloudHandoffSkipReason::CloudPane);
        }

        if terminal_view.as_ref(ctx).has_active_long_running_command() {
            return Err(AutoCloudHandoffSkipReason::LongRunningCommand);
        }

        let history = BlocklistAIHistoryModel::as_ref(ctx);
        let Some(conversation) = history.conversation(&conversation_id) else {
            return Err(AutoCloudHandoffSkipReason::ConversationNotLoaded { conversation_id });
        };

        let can_handoff_to_cloud = AISettings::as_ref(ctx).is_cloud_handoff_enabled(ctx);
        let active_model_not_cloud_runnable =
            !LLMPreferences::as_ref(ctx).is_active_base_model_cloud_runnable(terminal_view_id, ctx);
        if let Some(reason) = AutoCloudHandoffEligibility::from_conversation(
            conversation,
            can_handoff_to_cloud,
            self.attempted_conversation_ids.contains(&conversation_id),
            has_local_orchestrated_children(history, conversation_id),
            active_model_not_cloud_runnable,
        )
        .skip_reason()
        {
            return Err(reason);
        }

        Ok(AutoCloudHandoffCandidate {
            window_id,
            workspace,
            terminal_view_id,
            conversation_id,
        })
    }

    /// Marks the candidate as attempted and emits the handoff request.
    fn dispatch_handoff(
        &mut self,
        candidate: AutoCloudHandoffCandidate,
        trigger: AutoCloudHandoffTrigger,
        ctx: &mut ModelContext<Self>,
    ) {
        self.attempted_conversation_ids
            .insert(candidate.conversation_id);

        log::info!(
            "Triggering auto handoff to cloud for conversation {:?} in window {:?} via {trigger:?}",
            candidate.conversation_id,
            candidate.window_id,
        );
        ctx.emit(AutoCloudHandoffRequest {
            workspace: candidate.workspace,
            terminal_view_id: candidate.terminal_view_id,
            conversation_id: candidate.conversation_id,
            trigger,
        });
    }

    fn last_focused_local_conversation(
        ctx: &ModelContext<Self>,
    ) -> Option<(EntityId, AIConversationId)> {
        let active_agent_views = ActiveAgentViewsModel::as_ref(ctx);
        let conversation_id = match active_agent_views.get_last_focused_conversation()? {
            ConversationOrTaskId::ConversationId(conversation_id) => conversation_id,
            ConversationOrTaskId::TaskId(_) => return None,
        };
        // The last-focused terminal id can go stale (e.g. its pane was closed
        // or swapped) while the conversation lives on in another view. Prefer
        // the history model's owner mapping — it's the same mapping the
        // handoff flow validates against — then the agent-view registry, and
        // only fall back to the last-focused id.
        let terminal_view_id = BlocklistAIHistoryModel::as_ref(ctx)
            .terminal_surface_id_for_conversation(&conversation_id)
            .or_else(|| {
                active_agent_views.get_terminal_view_id_for_conversation(conversation_id, ctx)
            })
            .or_else(|| active_agent_views.get_last_focused_terminal_id())?;
        Some((terminal_view_id, conversation_id))
    }

    fn is_trigger_enabled(trigger: AutoCloudHandoffTrigger, ctx: &ModelContext<Self>) -> bool {
        match trigger {
            AutoCloudHandoffTrigger::MacOsSleep | AutoCloudHandoffTrigger::Uri => {
                AISettings::as_ref(ctx).is_auto_handoff_on_sleep_enabled(ctx)
            }
        }
    }
    fn find_workspace_and_terminal(
        terminal_view_id: EntityId,
        ctx: &ModelContext<Self>,
    ) -> Option<(WindowId, ViewHandle<Workspace>, ViewHandle<TerminalView>)> {
        WorkspaceRegistry::as_ref(ctx)
            .all_workspaces(ctx)
            .into_iter()
            .find_map(|(window_id, workspace)| {
                let terminal_view = workspace.as_ref(ctx).terminal_view(terminal_view_id, ctx)?;
                Some((window_id, workspace, terminal_view))
            })
    }
}

impl Entity for AutoCloudHandoffController {
    type Event = AutoCloudHandoffRequest;
}

impl SingletonEntity for AutoCloudHandoffController {}

/// Triggers an auto-handoff to the cloud. This is the entry point for the
/// `warp://.../auto_handoff_to_cloud` URI action; the real macOS sleep path
/// goes through the `SystemStats` subscription instead.
///
/// Callers that dispatch from inside an in-progress workspace view update
/// (e.g. the debug palette entry) must defer past that update before calling
/// this: `update_view` temporarily removes the dispatching workspace from its
/// window, so the synchronous workspace lookup here would otherwise miss it.
pub(crate) fn trigger_auto_handoff_to_cloud(
    trigger: AutoCloudHandoffTrigger,
    ctx: &mut AppContext,
) {
    AutoCloudHandoffController::handle(ctx).update(ctx, |controller, ctx| {
        controller.trigger(trigger, ctx);
    });
}

#[cfg(test)]
#[path = "auto_handoff_tests.rs"]
mod tests;

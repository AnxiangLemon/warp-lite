use vec1::Vec1;
use warp_core::features::FeatureFlag;
use warpui::{EntityId, ModelHandle};

use crate::ai::agent::AIAgentExchange;
use crate::ai::agent::conversation::AIConversation;
use crate::ai::blocklist::block::cli_controller::CLISubagentController;
use crate::ai::blocklist::history_model::CLIAgentConversation;
use crate::ai::blocklist::{
    BlocklistAIActionModel, BlocklistAIContextModel, BlocklistAIController,
};
use crate::ai::get_relevant_files::controller::GetRelevantFilesController;
use crate::terminal::find::TerminalFindModel;
use crate::terminal::model::session::active_session::ActiveSession;
use crate::terminal::model::terminal_model::BlockIndex;
use crate::terminal::model_events::ModelEventDispatcher;
use crate::terminal::session_types::{AIAgentExchangeId, AIConversationId};

/// Specifies how AI conversations should be restored when creating a TerminalView.
#[derive(Clone, Debug)]
pub enum ConversationRestorationInNewPaneType {
    /// Restore conversations from persistence during app startup.
    /// Contains the conversations to restore, already loaded from the database.
    /// Uses Vec1 to ensure at least one conversation is present.
    Startup {
        conversations: Vec1<AIConversation>,
        /// If set, the agent view was open in fullscreen mode for this conversation
        /// and should be restored after conversations are loaded.
        active_conversation_id: Option<AIConversationId>,
    },

    /// Load a conversation for the cloud conversation viewer or CLI.
    /// The conversation has already been converted from ConversationData.
    Historical {
        conversation: AIConversation,
        should_use_live_appearance: bool,
        /// The ambient agent task ID, if this is an ambient agent conversation.
        /// Used to display the session ended tombstone.
        ambient_agent_task_id: Option<crate::ai::ambient_agents::AmbientAgentTaskId>,
    },

    /// Fork an existing conversation into this new pane.
    /// This is like Historical but requires special persistence handling.
    Forked {
        conversation: AIConversation,
        /// True when the fork is paired with a follow-up prompt or summarize that
        /// will be sent immediately after restore.
        /// We skip the `couldn't find original conversation directory` ephemeral
        /// hint in that case so the warping indicator (gated on
        /// `ephemeral_message_model.current_message().is_none()` in
        /// `BlocklistAIStatusBar::render`) isn't suppressed by the hint.
        has_initial_query: bool,
    },

    /// Load a CLI agent conversation from its downloaded snapshot.
    HistoricalCLIAgent {
        conversation: CLIAgentConversation,
        should_use_live_appearance: bool,
    },
}

impl ConversationRestorationInNewPaneType {
    pub fn is_forked(&self) -> bool {
        matches!(self, Self::Forked { .. })
    }

    pub fn is_startup(&self) -> bool {
        matches!(self, Self::Startup { .. })
    }

    /// Whether restore-context hinting should run for this restoration mode.
    pub fn should_show_restore_context_hint(&self) -> bool {
        match self {
            Self::Startup { .. } => false,
            Self::Forked {
                has_initial_query, ..
            } => !has_initial_query,
            Self::Historical { .. } | Self::HistoricalCLIAgent { .. } => true,
        }
    }

    /// Use live appearance background color, and don't add a session restoration banner.
    pub fn should_use_live_appearance(&self) -> bool {
        match self {
            Self::Forked { .. } => true,
            Self::Historical {
                should_use_live_appearance,
                ..
            }
            | Self::HistoricalCLIAgent {
                should_use_live_appearance,
                ..
            } => FeatureFlag::AgentView.is_enabled() || *should_use_live_appearance,
            Self::Startup { .. } => false,
        }
    }

    /// Returns the initial working directory from the conversation, if available.
    pub fn initial_working_directory(&self) -> Option<String> {
        match self {
            Self::Historical { conversation, .. } | Self::Forked { conversation, .. } => {
                conversation.initial_working_directory()
            }
            Self::HistoricalCLIAgent { conversation, .. } => {
                conversation.metadata.working_directory.clone()
            }
            Self::Startup { .. } => None,
        }
    }

    /// Returns the working directory the newly-created pane's shell should start
    /// in when restoring this conversation.
    ///
    /// For a forked conversation we start the shell in the conversation's
    /// *current* (latest) working directory so the fork continues where the
    /// source conversation left off, rather than the directory it was originally
    /// started in (which is what `initial_working_directory` returns). If no
    /// later exchange recorded a working directory we fall back to the initial
    /// one. Other restoration modes keep using the initial working directory.
    pub fn startup_working_directory(&self) -> Option<String> {
        match self {
            Self::Forked { conversation, .. } => conversation
                .current_working_directory()
                .or_else(|| conversation.initial_working_directory()),
            Self::Startup { .. } | Self::Historical { .. } | Self::HistoricalCLIAgent { .. } => {
                self.initial_working_directory()
            }
        }
    }
}

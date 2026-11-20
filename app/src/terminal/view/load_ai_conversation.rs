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

/// Describes restore-context setup state for directory reconciliation and hinting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RestorationDirState {
    /// No directory issue — terminal is already in the right place.
    Unchanged,
    /// The conversation's directory doesn't exist on this machine.
    MissingOriginalDir,
    /// The terminal needs to cd into the conversation's directory.
    NeedsCd { path: String },
    /// Skipped auto-cd because this conversation wasn't started on this machine.
    SkippedNonLocalConversation,
}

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

/// Parameters needed for creating and inserting AI blocks
#[derive(Debug)]
pub struct AIBlockCreationParams {
    pub ai_controller: ModelHandle<BlocklistAIController>,
    pub get_relevant_files_controller: ModelHandle<GetRelevantFilesController>,
    pub ai_action_model: ModelHandle<BlocklistAIActionModel>,
    pub ai_context_model: ModelHandle<BlocklistAIContextModel>,
    pub cli_subagent_controller: ModelHandle<CLISubagentController>,
    pub find_model: ModelHandle<TerminalFindModel>,
    pub active_session: ModelHandle<ActiveSession>,
    pub model_events_handle: ModelHandle<ModelEventDispatcher>,
    pub terminal_view_id: EntityId,
    pub height: f32,
    pub conversation_id: AIConversationId,
    pub exchange_id: AIAgentExchangeId,
    pub working_directory: Option<String>,
    /// If this is populated, we have an actual block for a requested command, and
    /// this AI block should be inserted before command_block_index.
    /// Otherwise, we don't have an actual block and should create a dummy requested command block from the exchange output.
    pub command_block_index: Option<BlockIndex>,
    /// The exchange data used to process outputs for restoring code diffs, and dummy requested command blocks if command_block_index is None.
    pub exchange: AIAgentExchange,
    /// When true, uses the live (non-restored) appearance even though the block is restored.
    /// Used for forked conversations and cloud conversation viewer.
    pub use_live_appearance: bool,

    /// Whether this block is being restored as part of conversation restoration on app startup.
    pub is_restoring_on_startup: bool,
}

/// RestoredAIConversation stores a conversation to restore and any associated data we need for
/// restoration.
pub struct RestoredAIConversation {
    pub ai_conversation: AIConversation,
}

impl RestoredAIConversation {
    pub fn new(conversation: AIConversation) -> Self {
        RestoredAIConversation {
            ai_conversation: conversation,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreConversationEntryBehavior {
    /// Update the restored conversation as the pending/selected conversation.
    /// This enters Agent View for the restored conversation.
    EnterRestoredConversation,
    /// Restore blocks and history without changing Agent View state. Use this when the caller
    /// will explicitly enter Agent View after restoration.
    PreserveAgentViewState,
}

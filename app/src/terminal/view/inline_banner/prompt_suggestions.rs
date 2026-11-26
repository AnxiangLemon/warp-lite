use serde::Serialize;
use warpui::elements::{HighlightedHyperlink, MouseStateHandle};

use crate::ai::agent::{PassiveSuggestionTrigger, StaticQueryType};
use crate::terminal::session_types::AIConversationId;
use crate::terminal::view::PromptSuggestion;

/// Types of zero-state prompt suggestions.
#[derive(Debug, Copy, Clone, Serialize)]
pub enum ZeroStatePromptSuggestionType {
    Explain,
    Fix,
    Install,
    Code,
    Deploy,
    SomethingElse,
}

/// Places zero-stage prompt suggestions are surfaced.
#[derive(Debug, Copy, Clone, Serialize)]
pub enum ZeroStatePromptSuggestionTriggeredFrom {
    InputBar,
    AgentModeHomepage,
    TryAgentModeBanner,
    AgentManagementPopup,
}

impl ZeroStatePromptSuggestionType {
    /// Constant for the number of zero-state prompt suggestion types.
    pub const COUNT: usize = 5;

    pub fn query(&self) -> &'static str {
        match self {
            Self::Explain => "Explain this to me.",
            Self::Fix => "Help me fix this.",
            Self::Install => {
                "Help me install a binary/dependency. What information do I need to provide to you to do this?"
            }
            Self::Code => {
                "Help me write some code. What information do I need to provide to you to do this?"
            }
            Self::Deploy => {
                "Help me deploy my project. What information do I need to provide to you to do this?"
            }
            Self::SomethingElse => "Something else?",
        }
    }

    pub fn static_query_type(&self) -> Option<StaticQueryType> {
        match self {
            Self::Explain | Self::Fix => None,
            Self::Install => Some(StaticQueryType::Install),
            Self::Code => Some(StaticQueryType::Code),
            Self::Deploy => Some(StaticQueryType::Deploy),
            Self::SomethingElse => Some(StaticQueryType::SomethingElse),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PromptSuggestionBannerState {
    pub banner_id: usize,
    pub prompt_suggestion: PromptSuggestion,
    pub accept_button_mouse_state: MouseStateHandle,
    pub llm_warning_learn_more_hyperlink: HighlightedHyperlink,
    pub should_hide: bool,
    /// The trigger for this suggestion. `None` when the server indicated the
    /// trigger is not relevant to the suggestion (and should be omitted from
    /// the result sent back).
    pub trigger: Option<PassiveSuggestionTrigger>,

    /// The conversation that this suggestion should be associated with.
    /// Only populated when a prompt suggestion is generated in the agent view.
    pub conversation_id: Option<AIConversationId>,

    /// The server request token, used to construct a debug link (dogfood only).
    pub server_request_token: Option<String>,
}

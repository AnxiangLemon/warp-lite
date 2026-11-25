use std::rc::Rc;

use pathfinder_geometry::vector::vec2f;
use serde::Serialize;
use warp_core::channel::ChannelState;
use warp_core::features::FeatureFlag;
use warp_core::ui::theme::color::internal_colors::{neutral_2, neutral_3};
use warpui::elements::{
    ChildAnchor, ChildView, ConstrainedBox, Container, CornerRadius, CrossAxisAlignment, Empty,
    Fill, Flex, HighlightedHyperlink, Hoverable, Icon, MainAxisAlignment, MainAxisSize,
    MouseStateHandle, OffsetPositioning, ParentAnchor, ParentElement, ParentOffsetBounds, Radius,
    Shrinkable, Stack, Text,
};
use warpui::keymap::Keystroke;
use warpui::platform::Cursor;
use warpui::ui_components::components::{Coords, UiComponent, UiComponentStyles};
use warpui::{
    AppContext, Element, Entity, EventContext, ModelHandle, SingletonEntity, TypedActionView, View,
    ViewContext, ViewHandle,
};

use crate::ai::AIRequestUsageModel;
use crate::ai::agent::api::ServerConversationToken;
use crate::ai::agent::{PassiveSuggestionTrigger, StaticQueryType};
use crate::ai::blocklist::BlocklistAIInputModel;
use crate::ai::blocklist::prompt::prompt_alert::{
    PromptAlertEvent, PromptAlertState, PromptAlertView,
};
use crate::ai::predict::prompt_suggestions::ACCEPT_PROMPT_SUGGESTION_KEYBINDING;
use crate::appearance::Appearance;
use crate::server::ids::ServerId;
use crate::server::telemetry::InteractionSource;
use crate::settings::InputSettings;
use crate::terminal::session_types::AIConversationId;
use crate::terminal::view::passive_suggestions::PromptSuggestionResolution;
use crate::terminal::view::{ContextMenuAction, InputType, PromptSuggestion, TerminalAction};
use crate::ui_components::blended_colors;
use crate::ui_components::icons::Icon as WarpUIIcon;
use crate::util::bindings::keybinding_name_to_keystroke;
use crate::workspace::WorkspaceAction;
use crate::workspaces::user_workspaces::UserWorkspaces;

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

use crate::server::telemetry::InteractionSource;
use crate::terminal::view::CodeDiffAction;

#[derive(Copy, Clone, Debug)]
pub enum PromptSuggestionResolution {
    Accept {
        interaction_source: InteractionSource,
    },
    Reject {
        ctrl_c: bool,
    },
}

impl From<PromptSuggestionResolution> for CodeDiffAction {
    fn from(value: PromptSuggestionResolution) -> Self {
        match value {
            PromptSuggestionResolution::Accept { .. } => CodeDiffAction::Accept,
            PromptSuggestionResolution::Reject { .. } => CodeDiffAction::Reject,
        }
    }
}

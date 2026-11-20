mod legacy;
mod maa;
mod static_prompt_suggestions;

pub use legacy::PassiveSuggestionsModel as LegacyPassiveSuggestionsModel;
pub use maa::PassiveSuggestionsModel as MaaPassiveSuggestionsModel;
use warpui::ModelHandle;

#[derive(Clone)]
pub struct PassiveSuggestionsModels {
    pub legacy: ModelHandle<LegacyPassiveSuggestionsModel>,
    pub maa: ModelHandle<MaaPassiveSuggestionsModel>,
}

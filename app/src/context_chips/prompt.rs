use itertools::Itertools;
use serde::{Deserialize, Serialize};
use warpui::{Entity, ModelContext, ModelHandle, SingletonEntity};

pub use super::ContextChipKind;
use crate::settings::{InputSettings, InputSettingsChangedEvent, WarpPromptSeparator};
use crate::terminal::session_settings::{SessionSettings, SessionSettingsChangedEvent};

#[cfg(test)]
#[path = "prompt_tests.rs"]
mod tests;

#[derive(
    Clone,
    Debug,
    Default,
    Serialize,
    Deserialize,
    PartialEq,
    Eq,
    schemars::JsonSchema,
    settings_value::SettingsValue,
)]
#[schemars(description = "Configuration for a prompt chip.")]
pub struct ChipConfig {
    // TODO in the future
}

/// PromptChip holds the configuration of the specific chip in the prompt that the user set.
#[derive(
    Clone,
    Debug,
    Serialize,
    Deserialize,
    PartialEq,
    Eq,
    schemars::JsonSchema,
    settings_value::SettingsValue,
)]
#[schemars(description = "A chip in the prompt with its configuration.")]
pub struct PromptChip {
    #[schemars(description = "The type of context chip.")]
    chip: ContextChipKind,
    #[schemars(description = "Configuration options for this chip.")]
    config: ChipConfig,
}

impl PromptChip {
    fn new(chip: ContextChipKind, config: ChipConfig) -> Self {
        Self { chip, config }
    }
}

/// Deserialize prompt chips, silently dropping any with unrecognized chip kinds.
/// This ensures saved prompt configs remain intact when chip kinds are removed.
fn deserialize_prompt_chips<'de, D>(deserializer: D) -> Result<Vec<PromptChip>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let values: Vec<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    Ok(values
        .into_iter()
        .filter_map(|value| serde_json::from_value::<PromptChip>(value).ok())
        .collect())
}

/// Serializable configuration for the current prompt.
#[derive(
    Clone,
    Debug,
    Default,
    Serialize,
    Deserialize,
    PartialEq,
    Eq,
    schemars::JsonSchema,
    settings_value::SettingsValue,
)]
#[schemars(description = "Prompt layout configuration.")]
pub struct PromptConfiguration {
    #[serde(default, deserialize_with = "deserialize_prompt_chips")]
    #[schemars(description = "Ordered list of chips to display in the prompt.")]
    chips: Vec<PromptChip>,
    #[schemars(description = "Whether the prompt is displayed on the same line as the input.")]
    same_line_prompt_enabled: bool,
    /// The separator to use as a trailing character at the end of Warp prompt, if any.
    #[schemars(description = "Trailing separator character for the prompt.")]
    separator: WarpPromptSeparator,
}

#[derive(
    Clone,
    Debug,
    Default,
    Serialize,
    Deserialize,
    PartialEq,
    Eq,
    schemars::JsonSchema,
    settings_value::SettingsValue,
)]
#[schemars(
    description = "Whether using the default or a custom prompt layout.",
    rename_all = "snake_case"
)]
pub enum PromptSelection {
    #[default]
    #[schemars(description = "Use the default prompt.")]
    Default,
    #[schemars(description = "Use a custom prompt chip selection.")]
    CustomChipSelection(PromptConfiguration),
}

impl From<PromptConfiguration> for PromptSelection {
    fn from(config: PromptConfiguration) -> Self {
        Self::CustomChipSelection(config)
    }
}

impl PromptSelection {
    pub fn same_line_prompt_enabled(&self) -> bool {
        match self {
            PromptSelection::Default => false,
            PromptSelection::CustomChipSelection(config) => config.same_line_prompt_enabled(),
        }
    }

    pub fn separator(&self) -> WarpPromptSeparator {
        match self {
            PromptSelection::Default => WarpPromptSeparator::None,
            PromptSelection::CustomChipSelection(config) => config.separator(),
        }
    }
}

/// Prompt is the singleton entity that stores the selected prompt configuration.
pub struct Prompt {
    config: PromptConfiguration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptEvent {
    /// The prompt configuration changed.
    Changed,
}

impl Prompt {
    /// Creates a global singleton [`Prompt`] that responds to settings changes.
    pub fn new(ctx: &mut ModelContext<Self>) -> Self {
        let session_settings = SessionSettings::handle(ctx);
        ctx.subscribe_to_model(&session_settings, Self::handle_session_settings_change);
        let input_settings = InputSettings::handle(ctx);
        ctx.subscribe_to_model(&input_settings, Self::handle_input_settings_change);

        let initial_config = Self::from_user_settings(ctx);
        Self {
            config: initial_config,
        }
    }

    /// Builds the [`PromptConfiguration`] from current user settings.
    fn from_user_settings(ctx: &mut ModelContext<Self>) -> PromptConfiguration {
        let session_settings = SessionSettings::handle(ctx);
        let settings = session_settings.as_ref(ctx);
        match settings.saved_prompt.clone() {
            PromptSelection::Default => PromptConfiguration::default_prompt(),
            PromptSelection::CustomChipSelection(config) => config,
        }
    }

    /// Mock a prompt with the given chips.
    #[cfg(test)]
    pub fn mock_with(
        chips: impl IntoIterator<Item = ContextChipKind>,
        same_line_prompt_enabled: bool,
        separator: WarpPromptSeparator,
    ) -> Self {
        Self {
            config: PromptConfiguration::from_chips(chips, same_line_prompt_enabled, separator),
        }
    }

    /// Whether same line prompt is enabled for Warp prompt.
    pub fn same_line_prompt_enabled(&self) -> bool {
        self.config.same_line_prompt_enabled
    }

    /// The separator to be used for the Warp prompt.
    pub fn separator(&self) -> WarpPromptSeparator {
        self.config.separator
    }

    /// The chips included in the prompt, in order from left to right.
    pub fn chip_kinds(&self) -> Vec<ContextChipKind> {
        self.config.chip_kinds()
    }

    /// Updates the in-memory prompt configuration to reflect a settings change.
    fn handle_session_settings_change(
        &mut self,
        _: ModelHandle<SessionSettings>,
        event: &SessionSettingsChangedEvent,
        ctx: &mut ModelContext<Self>,
    ) {
        if matches!(event, SessionSettingsChangedEvent::SavedPrompt { .. }) {
            log::debug!("Loading new prompt configuration");
            self.config = Self::from_user_settings(ctx);
            ctx.emit(PromptEvent::Changed);
        }
    }

    fn handle_input_settings_change(
        &mut self,
        _: ModelHandle<InputSettings>,
        event: &InputSettingsChangedEvent,
        ctx: &mut ModelContext<Self>,
    ) {
        if matches!(event, InputSettingsChangedEvent::InputBoxTypeSetting { .. }) {
            self.config = Self::from_user_settings(ctx);
            ctx.emit(PromptEvent::Changed);
        }
    }
}

impl Entity for Prompt {
    type Event = PromptEvent;
}

impl SingletonEntity for Prompt {}

impl PromptConfiguration {
    /// The default Warp prompt, synthesized from legacy prompt settings.
    /// The order of chips is important and would affect a lot of users if rearranged.
    pub fn default_prompt() -> Self {
        let chips = [
            ContextChipKind::CondaEnvironment,
            ContextChipKind::VirtualEnvironment,
            ContextChipKind::Ssh,
            ContextChipKind::Subshell,
            ContextChipKind::NodeVersion,
            ContextChipKind::WorkingDirectory,
            ContextChipKind::KubernetesContext,
        ];
        Self::from_chips(chips, false, WarpPromptSeparator::None)
    }

    pub fn from_chips(
        chips: impl IntoIterator<Item = ContextChipKind>,
        same_line_prompt_enabled: bool,
        separator: WarpPromptSeparator,
    ) -> Self {
        Self {
            chips: chips
                .into_iter()
                .map(|chip| PromptChip::new(chip, Default::default()))
                .collect(),
            same_line_prompt_enabled,
            separator,
        }
    }

    pub fn chip_kinds(&self) -> Vec<ContextChipKind> {
        self.chips
            .iter()
            .map(|chip| chip.chip.clone())
            .collect_vec()
    }

    pub fn same_line_prompt_enabled(&self) -> bool {
        self.same_line_prompt_enabled
    }

    pub fn separator(&self) -> WarpPromptSeparator {
        self.separator
    }

    pub fn remove_chip(&mut self, chip: ContextChipKind) {
        self.chips.retain(|c| c.chip != chip);
    }

    pub fn add_chip_to_end(&mut self, chip: ContextChipKind) {
        self.chips.push(PromptChip::new(chip, Default::default()));
    }
}

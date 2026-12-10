// TODO: restrict what we make public here.
mod builtins;
pub mod context_chip;
pub mod current_prompt;
pub mod directory_fetcher;
pub mod display;
pub mod display_chip;
pub mod display_menu;
pub(crate) mod logging;
pub mod node_version_popup;
pub mod prompt;
pub mod prompt_snapshot;
pub mod spacing;

use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use warp_core::ui::color::blend::Blend;
use warp_core::ui::color::contrast::{MinimumAllowedContrast, high_enough_contrast};
use warp_core::ui::theme::{Fill, WarpTheme};
use warpui::color::ColorU;
use warpui::elements::Text;
use warpui::fonts::{Properties, Weight};

#[allow(unused_imports)]
pub use self::context_chip::{
    ChipAvailability, ChipDisabledReason, ChipRuntimeCapabilities, ExternalCommandsAvailability,
};
use self::context_chip::{ChipFingerprintInput, ChipRuntimePolicy, ContextChip, RefreshConfig};
use crate::appearance::Appearance;
use crate::themes::theme::PromptColors;
use crate::ui_components::icons::Icon;

/// The text shown by a context chip.
#[derive(Clone)]
pub struct RendererStyles {
    pub value_color: ColorU,
    pub font_properties: Properties,
}

impl RendererStyles {
    pub fn new(value_color: ColorU, font_properties: Properties) -> Self {
        Self {
            value_color,
            font_properties,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChipValue {
    Text(String),
}

impl ChipValue {
    pub fn as_text(&self) -> &str {
        let Self::Text(text) = self;
        text
    }
}

impl Default for ChipValue {
    fn default() -> Self {
        ChipValue::Text(String::new())
    }
}

impl std::fmt::Display for ChipValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_text())
    }
}

impl From<String> for ChipValue {
    fn from(s: String) -> Self {
        ChipValue::Text(s)
    }
}

/// The refresh settings for the date context chip.
/// unless the clock strikes midnight without the user running a command.
const DATE_REFRESH_CONFIG: RefreshConfig = RefreshConfig::Periodically {
    interval: Duration::from_secs(30 * 60),
};

/// The refresh settings for the time context chip.
const TIME_REFRESH_CONFIG: RefreshConfig = RefreshConfig::Periodically {
    interval: Duration::from_secs(1),
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChipResult {
    kind: ContextChipKind,
    value: Option<ChipValue>,
}

impl ChipResult {
    pub fn kind(&self) -> &ContextChipKind {
        &self.kind
    }

    pub fn value(&self) -> Option<&ChipValue> {
        self.value.as_ref()
    }
}

#[derive(
    Serialize,
    Deserialize,
    Clone,
    Debug,
    Eq,
    PartialEq,
    Hash,
    schemars::JsonSchema,
    settings_value::SettingsValue,
)]
#[schemars(
    description = "Type of prompt context chip.",
    rename_all = "snake_case"
)]
pub enum ContextChipKind {
    WorkingDirectory,
    Username,
    Hostname,
    Date,
    Time12,
    Time24,
    VirtualEnvironment,
    CondaEnvironment,
    NodeVersion,
    #[schemars(description = "A user-defined custom chip.")]
    Custom {
        title: String,
    },
    KubernetesContext,
    SvnBranch,
    SvnDirtyItems,
    // This is for backwards compatibility with the old "RemoteLogin" chip.
    // We originally had two different chips for different input types, this has since been consolidated.
    #[serde(alias = "RemoteLogin")]
    Ssh,
    Subshell,
}

impl ContextChipKind {
    pub fn to_chip(&self) -> Option<ContextChip> {
        match self {
            Self::WorkingDirectory => Some(ContextChip::builtin_with_runtime_policy(
                "Working Directory",
                builtins::working_directory,
                RefreshConfig::OnDemandOnly,
                ChipRuntimePolicy::new(
                    std::iter::empty::<&str>(),
                    false,
                    None,
                    [
                        ChipFingerprintInput::SessionId,
                        ChipFingerprintInput::WorkingDirectory,
                    ],
                ),
            )),
            Self::Username => Some(ContextChip::builtin_with_runtime_policy(
                "User",
                builtins::username,
                RefreshConfig::OnDemandOnly,
                ChipRuntimePolicy::new(
                    std::iter::empty::<&str>(),
                    false,
                    None,
                    [ChipFingerprintInput::SessionId],
                ),
            )),
            Self::Hostname => Some(ContextChip::builtin_with_runtime_policy(
                "Host",
                builtins::hostname,
                RefreshConfig::OnDemandOnly,
                ChipRuntimePolicy::new(
                    std::iter::empty::<&str>(),
                    false,
                    None,
                    [ChipFingerprintInput::SessionId],
                ),
            )),
            Self::VirtualEnvironment => Some(ContextChip::builtin_with_runtime_policy(
                "Python Virtualenv",
                builtins::virtual_environment,
                RefreshConfig::OnDemandOnly,
                ChipRuntimePolicy::new(
                    std::iter::empty::<&str>(),
                    false,
                    None,
                    [
                        ChipFingerprintInput::SessionId,
                        ChipFingerprintInput::PythonVirtualenv,
                    ],
                ),
            )),
            Self::CondaEnvironment => Some(ContextChip::builtin_with_runtime_policy(
                "Conda Environment",
                builtins::conda_environment,
                RefreshConfig::OnDemandOnly,
                ChipRuntimePolicy::new(
                    std::iter::empty::<&str>(),
                    false,
                    None,
                    [
                        ChipFingerprintInput::SessionId,
                        ChipFingerprintInput::CondaEnvironment,
                    ],
                ),
            )),
            Self::NodeVersion => Some(ContextChip::builtin_with_runtime_policy(
                "Node.js Version",
                builtins::node_version,
                RefreshConfig::OnDemandOnly,
                ChipRuntimePolicy::new(
                    std::iter::empty::<&str>(),
                    false,
                    None,
                    [
                        ChipFingerprintInput::SessionId,
                        ChipFingerprintInput::NodeVersion,
                    ],
                ),
            )),
            Self::Date => Some(ContextChip::builtin(
                "Date",
                builtins::date,
                DATE_REFRESH_CONFIG,
            )),
            Self::Time12 => Some(ContextChip::builtin(
                "Time (12-hour format)",
                builtins::time12,
                TIME_REFRESH_CONFIG,
            )),
            Self::Time24 => Some(ContextChip::builtin(
                "Time (24-hour format)",
                builtins::time24,
                TIME_REFRESH_CONFIG,
            )),
            Self::Custom { title } => {
                log::warn!("Tried to use custom chip {title}");
                None
            }
            Self::KubernetesContext => Some(ContextChip::shell_builtin(
                "Kubernetes Context",
                builtins::kubernetes_current_context(),
                RefreshConfig::OnDemandOnly,
            )),
            Self::SvnBranch => Some(ContextChip::shell_builtin(
                "Svn Branch",
                builtins::svn_branch_context(),
                RefreshConfig::OnDemandOnly,
            )),
            Self::SvnDirtyItems => Some(ContextChip::shell_builtin(
                "Svn Uncommitted File Count",
                builtins::svn_dirty_items(),
                RefreshConfig::OnDemandOnly,
            )),
            Self::Ssh => Some(ContextChip::builtin(
                "Remote Login",
                builtins::ssh_session,
                RefreshConfig::OnDemandOnly,
            )),
            Self::Subshell => Some(ContextChip::builtin(
                "subshell",
                builtins::subshell,
                RefreshConfig::OnDemandOnly,
            )),
        }
    }

    pub fn default_styles(&self, appearance: &Appearance) -> RendererStyles {
        let prompt_colors: PromptColors = appearance.theme().clone().into();

        let color = match self {
            Self::WorkingDirectory => prompt_colors.input_prompt_pwd,
            Self::Username => prompt_colors.input_prompt_user_and_host,
            Self::Hostname => prompt_colors.input_prompt_user_and_host,
            Self::VirtualEnvironment => prompt_colors.input_prompt_virtual_env,
            Self::CondaEnvironment => prompt_colors.input_prompt_virtual_env,
            Self::NodeVersion => prompt_colors.input_prompt_virtual_env,
            Self::Date => prompt_colors.input_prompt_date,
            Self::Time12 => prompt_colors.input_prompt_time,
            Self::Time24 => prompt_colors.input_prompt_time,
            Self::KubernetesContext => prompt_colors.input_prompt_kubernetes,
            Self::SvnBranch => prompt_colors.input_prompt_branch,
            Self::SvnDirtyItems => prompt_colors.input_prompt_svn,
            Self::Ssh => prompt_colors.input_prompt_ssh,
            Self::Subshell => prompt_colors.input_prompt_subshell,
            Self::Custom { .. } => ColorU::new(255, 255, 255, 255),
        };

        let font_properties = Properties::default().weight(Weight::Semibold);

        RendererStyles::new(color, font_properties)
    }

    /// Formats a value of this context chip for display.
    ///
    /// This is temporary until chip prefixes/suffixes are user-configurable.
    /// Keep in sync with [`display::PromptDisplay`].
    pub fn display_value(&self, value: &ChipValue) -> String {
        let text = value.to_string();
        match self {
            Self::KubernetesContext => format!("⎈ {text}"),
            Self::SvnBranch => format!("svn:({text})"),
            Self::SvnDirtyItems => format!("±{text}"),
            _ => text,
        }
    }

    /// Whether or not a context chip should render given the current command
    /// in the input.
    pub fn should_render(&self, command: &str, aliases: &HashMap<SmolStr, String>) -> bool {
        match self {
            Self::KubernetesContext => {
                const KUBERNETES_COMMANDS: [&str; 20] = [
                    "kubectl",
                    "helm",
                    "kubens",
                    "kubectx",
                    "oc",
                    "istioctl",
                    "kogito",
                    "k9s",
                    "helmfile",
                    "flux",
                    "fluxctl",
                    "stern",
                    "kubeseal",
                    "skaffold",
                    "kubent",
                    "kubecolor",
                    "cmctl",
                    "sparkctl",
                    "etcd",
                    "fubectl",
                ];

                command.split_whitespace().next().is_some_and(|first_word| {
                    KUBERNETES_COMMANDS.contains(&first_word)
                        || aliases.get(first_word).is_some_and(|expanded| {
                            KUBERNETES_COMMANDS.contains(&expanded.as_str())
                        })
                })
            }

            // All other chips unconditionally render
            _ => true,
        }
    }

    pub fn udi_icon(&self) -> Option<Icon> {
        match self {
            Self::WorkingDirectory => Some(Icon::Folder),
            Self::Username | Self::Ssh => Some(Icon::User),
            Self::Hostname => Some(Icon::Laptop),
            Self::Date => Some(Icon::CalendarDate),
            Self::Time12 | Self::Time24 => Some(Icon::Clock),
            Self::VirtualEnvironment | Self::CondaEnvironment | Self::Subshell => {
                Some(Icon::Terminal)
            }
            Self::NodeVersion => Some(Icon::NodeJS),
            Self::SvnBranch => Some(Icon::GitBranch),
            Self::SvnDirtyItems => Some(Icon::File),
            Self::KubernetesContext => Some(Icon::Globe),
            Self::Custom { .. } => None,
        }
    }
}

/// Formats given context chips as an unstylized string.
/// Compared to displaying individual chips, certain chips when combined are displayed differently.
pub fn chips_to_string(chips: impl Iterator<Item = ChipResult>) -> String {
    let mut prompt = String::new();
    let mut visible_chips = chips
        .into_iter()
        .filter_map(|chip_result| Some((chip_result.kind, chip_result.value?)))
        .peekable();
    while let Some((chip_kind, current_value)) = visible_chips.next() {
        // This is temporary, until we design more generic chip formatting.
        let next_chip_kind = visible_chips.peek().map(|(next_kind, _)| next_kind);
        let chip_display_value = chip_kind.display_value(&current_value);
        prompt.push_str(&chip_display_value);
        match (chip_kind, next_chip_kind) {
            // Omit the space between adjacent Svn chips.
            (ContextChipKind::SvnBranch, Some(ContextChipKind::SvnDirtyItems)) => (),
            (_, Some(_)) => {
                // Add padding after non-empty chips.
                if !chip_display_value.is_empty() {
                    prompt.push(' ');
                }
            }
            _ => (),
        }
    }
    prompt
}

/// The label/icon color for a chip drawn on `background`.
///
/// Chips normally use the muted `sub_text_color` (which is `font_color` at 60%
/// opacity). Because the contrast machinery is alpha-blind, that muted color can
/// composite to a faint mid-grey that drops below WCAG AA on light themes,
/// making chip labels hard to read. So we keep the muted look wherever it is
/// still legible (e.g. dark themes) and only fall back to the fully-opaque,
/// contrast-enforced `font_color` where the muted color would be sub-AA.
pub(crate) fn readable_chip_label_color(theme: &WarpTheme, background: Fill) -> ColorU {
    let muted = theme.sub_text_color(background).into_solid();
    let solid_background = background.into_solid();
    if high_enough_contrast(
        solid_background.blend(&muted),
        solid_background,
        MinimumAllowedContrast::Text,
    ) {
        muted
    } else {
        theme.font_color(background).into_solid()
    }
}

/// Helper function that adds specific styling to chips' text element.
/// Keeps chips in both editor and input in sync.
/// Keep in sync with [`ContextChipKind::display_value`]
pub fn render_text_from_kind(
    text: &mut Text,
    kind: ContextChipKind,
    value: String,
    appearance: &Appearance,
) {
    let styles = kind.default_styles(appearance);
    let prompt_colors: PromptColors = appearance.theme().clone().into();

    // Keep in sync with `ContextChipKind::display_value`
    match kind {
        ContextChipKind::SvnBranch => {
            text.add_text_with_highlights(
                "svn:(",
                prompt_colors.input_prompt_svn,
                styles.font_properties,
            );
        }
        ContextChipKind::SvnDirtyItems => {
            text.add_text_with_highlights(
                "±",
                prompt_colors.input_prompt_svn,
                styles.font_properties,
            );
        }
        ContextChipKind::KubernetesContext => {
            text.add_text_with_highlights(
                "⎈ ",
                prompt_colors.input_prompt_kubernetes,
                Properties::default().weight(Weight::Thin),
            );
        }
        _ => (),
    }

    text.add_text_with_highlights(value, styles.value_color, styles.font_properties);

    if kind == ContextChipKind::SvnBranch {
        text.add_text_with_highlights(")", prompt_colors.input_prompt_svn, styles.font_properties);
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

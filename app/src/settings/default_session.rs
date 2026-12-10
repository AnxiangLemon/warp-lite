use std::path::Path;

use settings::{Setting, SupportedPlatforms, define_settings_group};
use strum_macros::EnumIter;
use warpui::{AppContext, SingletonEntity};

use crate::tab_configs::TabConfig;
use crate::user_config::WarpConfig;

#[derive(
    Default,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    PartialEq,
    Copy,
    Clone,
    EnumIter,
    schemars::JsonSchema,
    settings_value::SettingsValue,
)]
#[schemars(
    description = "Default mode for new sessions.",
    rename_all = "snake_case"
)]
pub enum DefaultSessionMode {
    #[default]
    #[serde(alias = "Agent", alias = "CloudAgent", alias = "DockerSandbox")]
    Terminal,
    TabConfig,
}

settings::macros::implement_setting_for_enum!(
    DefaultSessionMode,
    DefaultSessionSettings,
    SupportedPlatforms::ALL,
    surface: settings::SettingSurfaces::GUI,
    private: false,
    toml_path: "general.default_session_mode",
    description: "The default mode for new terminal sessions.",
);

define_settings_group!(DefaultSessionSettings, settings: [
    default_session_mode_internal: DefaultSessionMode,
    default_tab_config_path: DefaultTabConfigPath {
        type: String,
        default: String::new(),
        supported_platforms: SupportedPlatforms::ALL,
        surface: settings::SettingSurfaces::GUI,
        private: false,
        toml_path: "general.default_tab_config_path",
    }
]);

impl DefaultSessionSettings {
    pub fn default_session_mode(&self) -> DefaultSessionMode {
        *self.default_session_mode_internal.value()
    }

    pub fn default_tab_config_path(&self) -> &str {
        &self.default_tab_config_path
    }

    pub fn resolved_default_tab_config(&self, app: &AppContext) -> Option<TabConfig> {
        let path = Path::new(self.default_tab_config_path());
        if path.as_os_str().is_empty() {
            return None;
        }
        WarpConfig::as_ref(app)
            .tab_configs()
            .iter()
            .find(|config| config.source_path.as_deref() == Some(path))
            .cloned()
    }
}

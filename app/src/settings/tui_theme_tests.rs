use settings::{Setting, SyncToCloud};
use settings_value::SettingsValue;

use super::{TuiTheme, TuiThemeSetting};

#[test]
fn theme_names_parse_case_insensitively() {
    assert_eq!("auto".parse(), Ok(TuiTheme::Auto));
    assert_eq!("LIGHT".parse(), Ok(TuiTheme::Light));
    assert_eq!("dark".parse(), Ok(TuiTheme::Dark));
    assert!("sepia".parse::<TuiTheme>().is_err());
}

#[test]
fn theme_values_use_lowercase_file_representation() {
    assert_eq!(TuiTheme::Auto.to_file_value(), serde_json::json!("auto"));
    assert_eq!(TuiTheme::Light.to_file_value(), serde_json::json!("light"));
    assert_eq!(TuiTheme::Dark.to_file_value(), serde_json::json!("dark"));
    assert_eq!(
        TuiTheme::from_file_value(&serde_json::json!("light")),
        Some(TuiTheme::Light)
    );
    assert_eq!(
        TuiTheme::from_file_value(&serde_json::json!("auto")),
        Some(TuiTheme::Auto)
    );
}

#[test]
fn theme_setting_is_tui_local_and_defaults_to_automatic_detection() {
    let setting = TuiThemeSetting::new(None);

    assert_eq!(TuiThemeSetting::toml_path(), Some("appearance.theme"));
    assert_eq!(TuiThemeSetting::sync_to_cloud(), SyncToCloud::Never);
    assert_eq!(setting.value(), &TuiTheme::Auto);
    assert!(!setting.is_value_explicitly_set());
}

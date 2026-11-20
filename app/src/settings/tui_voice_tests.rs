use settings::Setting;
use settings_value::SettingsValue;

use super::{TuiVoiceInputHoldKey, TuiVoiceInputHoldKeySetting};

#[test]
fn tui_voice_setting_defaults_to_none_and_round_trips() {
    assert_eq!(
        TuiVoiceInputHoldKeySetting::default_value(),
        TuiVoiceInputHoldKey::default()
    );
    assert_eq!(
        TuiVoiceInputHoldKey::default().to_file_value(),
        serde_json::json!("none")
    );

    let value = serde_json::json!("control_left");
    let parsed = TuiVoiceInputHoldKey::from_file_value(&value).expect("valid enum value");
    assert_eq!(parsed, TuiVoiceInputHoldKey::ControlLeft);
    assert_eq!(parsed.to_file_value(), value);
}

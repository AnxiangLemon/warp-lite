use warpui::AppContext;
use warpui::keymap::FixedBinding;

#[derive(Debug, Clone)]
pub enum EnvironmentSetupModeSelectorAction {
    SelectRemoteGitHub,
    SelectLocalRepositories,
    Dismiss,
    HoveredIn(usize),
    ArrowUp,
    ArrowDown,
    Enter,
}

pub fn init(app: &mut AppContext) {
    use warpui::keymap::macros::*;

    app.register_fixed_bindings(vec![
        FixedBinding::new(
            "escape",
            EnvironmentSetupModeSelectorAction::Dismiss,
            id!("EnvironmentSetupModeSelector"),
        ),
        FixedBinding::new(
            "enter",
            EnvironmentSetupModeSelectorAction::Enter,
            id!("EnvironmentSetupModeSelector"),
        ),
        FixedBinding::new(
            "numpadenter",
            EnvironmentSetupModeSelectorAction::Enter,
            id!("EnvironmentSetupModeSelector"),
        ),
        FixedBinding::new(
            "up",
            EnvironmentSetupModeSelectorAction::ArrowUp,
            id!("EnvironmentSetupModeSelector"),
        ),
        FixedBinding::new(
            "down",
            EnvironmentSetupModeSelectorAction::ArrowDown,
            id!("EnvironmentSetupModeSelector"),
        ),
        FixedBinding::new(
            "tab",
            EnvironmentSetupModeSelectorAction::ArrowDown,
            id!("EnvironmentSetupModeSelector"),
        ),
        FixedBinding::new(
            "shift-tab",
            EnvironmentSetupModeSelectorAction::ArrowUp,
            id!("EnvironmentSetupModeSelector"),
        ),
    ]);
}

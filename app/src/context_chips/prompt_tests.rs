use settings::Setting as _;
use warpui::{App, SingletonEntity};

use super::Prompt;
use crate::context_chips::ContextChipKind;
use crate::context_chips::prompt::{PromptConfiguration, PromptSelection};
use crate::settings::WarpPromptSeparator;
use crate::terminal::session_settings::SessionSettings;
use crate::test_util::settings::initialize_settings_for_tests;

fn initialize_app(app: &mut App) {
    initialize_settings_for_tests(app);
}

#[test]
fn test_prompt_settings() {
    App::test((), |mut app| async move {
        initialize_app(&mut app);

        let session_settings = SessionSettings::handle(&app);
        let default_prompt = PromptConfiguration::default_prompt();

        let prompt = app.add_singleton_model(Prompt::new);

        // First, the default prompt should be set.
        let current_prompt_chips = prompt.read(&app, |prompt, _| prompt.chip_kinds());
        assert_eq!(current_prompt_chips, default_prompt.chip_kinds());
        session_settings.read(&app, |settings, _| {
            assert_eq!(settings.saved_prompt.to_owned(), PromptSelection::Default)
        });

        // Now, set a new prompt.
        let new_chips = [ContextChipKind::Ssh, ContextChipKind::WorkingDirectory];
        let selection =
            PromptConfiguration::from_chips(new_chips.clone(), false, WarpPromptSeparator::None);
        session_settings.update(&mut app, |settings, ctx| {
            settings
                .saved_prompt
                .set_value(selection.into(), ctx)
                .expect("Saving prompt failed");
        });

        // The configuration should be updated both in-memory and in settings.
        let new_prompt_chips = prompt.read(&app, |prompt, _| prompt.chip_kinds());
        assert_eq!(
            new_prompt_chips,
            vec![ContextChipKind::Ssh, ContextChipKind::WorkingDirectory]
        );
        session_settings.read(&app, |settings, _| {
            assert_eq!(
                settings.saved_prompt.to_owned(),
                PromptConfiguration::from_chips(new_chips, false, WarpPromptSeparator::None).into()
            );
        });

        // If we reset the prompt, settings are cleared.
        session_settings.update(&mut app, |settings, ctx| {
            settings
                .saved_prompt
                .set_value(PromptSelection::Default, ctx)
                .expect("Saving prompt failed");
        });
        let reset_prompt_chips = prompt.read(&app, |prompt, _| prompt.chip_kinds());
        assert_eq!(reset_prompt_chips, default_prompt.chip_kinds());
        session_settings.read(&app, |settings, _| {
            assert_eq!(settings.saved_prompt.to_owned(), PromptSelection::Default);
        });
    });
}

#[test]
fn prompt_load_drops_removed_chip_kinds() {
    let saved: PromptConfiguration = serde_json::from_value(serde_json::json!({
        "chips": [
            {"chip": "WorkingDirectory", "config": {}},
            {"chip": "ShellGitBranch", "config": {}},
            {"chip": "GitDiffStats", "config": {}},
            {"chip": "GithubPullRequest", "config": {}}
        ],
        "same_line_prompt_enabled": true,
        "separator": "DollarSign"
    }))
    .expect("read legacy prompt");
    assert_eq!(saved.chip_kinds(), vec![ContextChipKind::WorkingDirectory]);
    assert!(saved.same_line_prompt_enabled());
    assert_eq!(saved.separator(), WarpPromptSeparator::DollarSign);
}

#[test]
fn lite_default_prompt_keeps_local_terminal_context() {
    let chips = PromptConfiguration::default_prompt().chip_kinds();
    assert!(chips.contains(&ContextChipKind::WorkingDirectory));
    assert!(chips.contains(&ContextChipKind::VirtualEnvironment));
}

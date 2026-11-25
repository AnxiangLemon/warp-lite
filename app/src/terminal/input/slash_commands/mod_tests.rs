use crate::features::FeatureFlag;
use crate::search::slash_command_menu::static_commands::{
    Availability, SlashCommandKind, commands,
};

const BASELINE_AVAILABILITY: Availability = Availability::AGENT_VIEW
    .union(Availability::AI_ENABLED)
    .union(Availability::NO_LRC_CONTROL);

#[test]
fn tui_commands_have_typed_identities_and_explicit_surface_support() {
    for (command, expected) in [
        (&*commands::AGENT, SlashCommandKind::Agent),
        (&*commands::NEW, SlashCommandKind::New),
        (&*commands::COMPACT, SlashCommandKind::Compact),
        (&commands::COST, SlashCommandKind::Cost),
        (&*commands::PLAN, SlashCommandKind::Plan),
        (&*commands::MODEL, SlashCommandKind::Model),
        (
            &*commands::CREATE_NEW_PROJECT,
            SlashCommandKind::CreateNewProject,
        ),
        (
            &commands::EXPORT_TO_CLIPBOARD,
            SlashCommandKind::ExportToClipboard,
        ),
        (&*commands::EXPORT_TO_FILE, SlashCommandKind::ExportToFile),
        (&*commands::MOVE_TO_CLOUD, SlashCommandKind::MoveToCloud),
        (&commands::AUTO_APPROVE, SlashCommandKind::AutoApprove),
        (&commands::MCP, SlashCommandKind::Mcp),
        (&commands::EXIT, SlashCommandKind::Exit),
        (&commands::LOGOUT, SlashCommandKind::Logout),
        (&commands::VIEW_LOGS, SlashCommandKind::ViewLogs),
        (&commands::VOICE, SlashCommandKind::Voice),
        (&commands::THEME, SlashCommandKind::Theme),
    ] {
        assert_eq!(
            command.kind, expected,
            "{} should have its typed command identity",
            command.name
        );
        assert!(command.supports_surface(settings::SettingsMode::Tui));
    }

    let command = &*commands::ORCHESTRATE;
    assert_eq!(command.kind, SlashCommandKind::Orchestrate);
    assert!(command.supports_surface(settings::SettingsMode::Tui));
    assert!(command.supports_surface(settings::SettingsMode::Gui));
}

#[test]
fn not_cloud_agent_commands_are_only_active_outside_cloud_mode() {
    let local_context = BASELINE_AVAILABILITY | Availability::NOT_CLOUD_AGENT;
    assert!(commands::AGENT.is_active(local_context));
    assert!(commands::NEW.is_active(local_context));

    let cloud_context = BASELINE_AVAILABILITY;
    assert!(!commands::AGENT.is_active(cloud_context));
    assert!(!commands::NEW.is_active(cloud_context));

    let _cloud_mode_input_v2 = FeatureFlag::CloudModeInputV2.override_enabled(true);
    let cloud_mode_v2_context = BASELINE_AVAILABILITY | Availability::CLOUD_MODE_V2_COMPOSER;
    assert!(!commands::AGENT.is_active(cloud_mode_v2_context));
    assert!(!commands::NEW.is_active(cloud_mode_v2_context));
}

#[test]
fn cloud_mode_v2_commands_are_active_only_in_cloud_mode_v2_context() {
    let cloud_context = BASELINE_AVAILABILITY;
    assert!(!commands::HARNESS.is_active(cloud_context));

    let _cloud_mode_input_v2 = FeatureFlag::CloudModeInputV2.override_enabled(true);
    let cloud_mode_v2_context = BASELINE_AVAILABILITY | Availability::CLOUD_MODE_V2_COMPOSER;
    assert!(commands::PLAN.is_active(cloud_mode_v2_context));
    assert!(commands::MODEL.is_active(cloud_mode_v2_context));
    assert!(commands::HARNESS.is_active(cloud_mode_v2_context));
}

#[cfg(windows)]
mod windows {
    use std::sync::Arc;

    use super::super::*;
    use crate::terminal::ShellLaunchData;
    use crate::terminal::model::session::SessionInfo;
    use crate::terminal::model::session::command_executor::testing::TestCommandExecutor;
    use crate::terminal::shell::ShellType;
}

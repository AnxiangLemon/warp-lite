use warpui::integration::TestStep;
use warpui::{SingletonEntity, async_assert, async_assert_eq};

use crate::auth::AuthStateProvider;
use crate::network::{NetworkStatus, NetworkStatusKind};
use crate::util::bindings::keybinding_name_to_display_string;

pub fn assert_logged_out() -> TestStep {
    TestStep::new("Assert no account is active").add_assertion(|app, _| {
        AuthStateProvider::handle(app).read(app, |provider, _| {
            async_assert!(
                !provider.get().is_logged_in(),
                "No account should be active"
            )
        })
    })
}

pub fn assert_lite_runtime_services_are_absent() -> TestStep {
    TestStep::new("Assert Lite has no AI or Git runtime models or hidden login views").add_assertion(
        |app, window_id| {
            crate::integration_testing::view_getters::workspace_view(app, window_id).read(
                app,
                |_, ctx| {
                    let registered = [
                        ("local workflows", ctx.has_singleton_model::<crate::workflows::local_workflows::LocalWorkflows>()),
                        ("Git status", ctx.has_singleton_model::<crate::code_review::git_repo_model::GitRepoModels>()),
                        ("Git repository scan", ctx.has_singleton_model::<repo_metadata::RepoMetadataModel>()),
                        ("AI usage", ctx.has_singleton_model::<crate::ai::request_usage_model::AIRequestUsageModel>()),
                        ("provider keys", ctx.has_singleton_model::<::ai::api_keys::ApiKeyManager>()),
                        ("agent history", ctx.has_singleton_model::<crate::ai::blocklist::BlocklistAIHistoryModel>()),
                        ("active agents", ctx.has_singleton_model::<crate::ai::active_agent_views_model::ActiveAgentViewsModel>()),
                        ("CLI agents", ctx.has_singleton_model::<crate::terminal::cli_agent_sessions::CLIAgentSessionsModel>()),
                        ("MCP", ctx.has_singleton_model::<crate::ai::mcp::TemplatableMCPServerManager>()),
                        ("code index", ctx.has_singleton_model::<::ai::index::full_source_code_embedding::manager::CodebaseIndexManager>()),
                        ("project context", ctx.has_singleton_model::<::ai::project_context::model::ProjectContextModel>()),
                    ];
                    let login_views = [
                        ("authentication", ctx.views_of_type::<crate::auth::auth_view_modal::AuthView>(window_id).expect("workspace window exists").len()),
                        ("authentication override", ctx.views_of_type::<crate::auth::auth_override_warning_modal::AuthOverrideWarningModal>(window_id).expect("workspace window exists").len()),
                        ("SSO", ctx.views_of_type::<crate::auth::needs_sso_link_view::NeedsSsoLinkView>(window_id).expect("workspace window exists").len()),
                        ("login slide", ctx.views_of_type::<crate::auth::login_slide::LoginSlideView>(window_id).expect("workspace window exists").len()),
                        ("agent onboarding", ctx.views_of_type::<onboarding::AgentOnboardingView>(window_id).expect("workspace window exists").len()),
                        ("paste authentication token", ctx.views_of_type::<crate::auth::paste_auth_token_modal::PasteAuthTokenModalView>(window_id).expect("workspace window exists").len()),
                    ];
                    async_assert!(
                        registered.iter().all(|(_, present)| !present)
                            && login_views.iter().all(|(_, count)| *count == 0),
                        "Unexpected runtime models: {registered:?}; hidden login views: {login_views:?}"
                    )
                },
            )
        },
    )
}

fn set_and_assert_network_status(status: NetworkStatusKind) -> TestStep {
    TestStep::new("Set and assert network status")
        .with_action(move |app, _, _| {
            NetworkStatus::handle(app).update(app, |network_status, ctx| {
                if matches!(status, NetworkStatusKind::Online) {
                    network_status.reachability_changed(true, ctx);
                } else {
                    network_status.reachability_changed(false, ctx);
                }
            });
        })
        .add_assertion(move |app, _| {
            NetworkStatus::handle(app).read(app, |network_status, _| {
                async_assert!(
                    network_status.status() == status,
                    "network status is correct"
                )
            })
        })
}

pub fn go_offline() -> TestStep {
    set_and_assert_network_status(NetworkStatusKind::Offline)
}

pub fn go_online() -> TestStep {
    set_and_assert_network_status(NetworkStatusKind::Online)
}

pub fn assert_binding_display_string(
    binding: &'static str,
    display_string: Option<&'static str>,
) -> TestStep {
    TestStep::new("Assert a binding's display string").add_named_assertion(
        format!("Binding {binding} should have display string {display_string:?}"),
        move |app, _| {
            app.update(|ctx| {
                async_assert_eq!(
                    keybinding_name_to_display_string(binding, ctx).as_deref(),
                    display_string
                )
            })
        },
    )
}

use url::Url;
use warpui::{App, EntityId};

use super::*;
use crate::ai::llms::{AvailableLLMs, LLMId, LLMInfo, LLMPreferences, ModelsByFeature};
use crate::server::server_api::ClientError;
fn attachment() -> AttachmentInput {
    AttachmentInput {
        file_name: "context.txt".to_owned(),
        mime_type: "text/plain".to_owned(),
        data: "hello".to_owned(),
    }
}

fn add_model(app: &mut App) -> warpui::ModelHandle<AmbientAgentViewModel> {
    app.add_model(|ctx| AmbientAgentViewModel::new(EntityId::new(), ctx))
}

fn install_default_agent_mode_model(
    model: &warpui::ModelHandle<AmbientAgentViewModel>,
    app: &mut App,
    info: LLMInfo,
) {
    let default_id = info.id.clone();
    model.update(app, |_model, ctx| {
        let models = ModelsByFeature {
            agent_mode: AvailableLLMs::new(default_id, vec![info], None)
                .expect("valid available llms"),
            ..Default::default()
        };
        LLMPreferences::handle(ctx).update(ctx, |prefs, ctx| {
            prefs.update_feature_model_choices(Ok(models), ctx);
        });
    });
}

fn retry_request(prompt: impl Into<String>) -> SpawnAgentRequest {
    SpawnAgentRequest {
        prompt: Some(prompt.into()),
        mode: crate::server::server_api::ai::UserQueryMode::Normal,
        config: Some(AgentConfigSnapshot {
            environment_id: Some("env-123".to_string()),
            model_id: Some("model-123".to_string()),
            worker_host: Some("worker-123".to_string()),
            computer_use_enabled: Some(false),
            ..Default::default()
        }),
        title: Some("Retry title".to_string()),
        team: Some(true),
        agent_identity_uid: Some("agent-123".to_string()),
        skill: None,
        attachments: vec![attachment()],
        interactive: Some(true),
        parent_run_id: Some("parent-run-123".to_string()),
        runtime_skills: vec!["runtime-skill".to_string()],
        referenced_attachments: vec!["referenced-attachment".to_string()],
        conversation_id: Some("conversation-123".to_string()),
        initial_snapshot_token: Some(
            serde_json::from_str("\"snapshot-token-123\"").expect("snapshot token should parse"),
        ),
        snapshot_disabled: Some(true),
        orchestration_handoff: None,
    }
}

fn test_environment_id() -> ServerId {
    ServerId::from(123)
}

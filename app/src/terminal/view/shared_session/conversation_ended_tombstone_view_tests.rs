use chrono::Utc;

use crate::ai::ambient_agents::task::{RequestUsage, TaskPrincipalInfo, TaskStatusMessage};
use crate::ai::ambient_agents::{AmbientAgentTask, AmbientAgentTaskState};
use crate::ai::artifacts::Artifact;
use crate::ai::blocklist::format_credits;

const INFERENCE_COST: f64 = 1.5;
const COMPUTE_COST: f64 = 3.0;
const PLATFORM_COST: f64 = 2.5;

fn task_with_run_time_and_credits() -> AmbientAgentTask {
    let started_at = Utc::now();
    AmbientAgentTask {
        task_id: "550e8400-e29b-41d4-a716-000000005000".parse().unwrap(),
        parent_run_id: None,
        title: "Task".to_string(),
        state: AmbientAgentTaskState::Succeeded,
        prompt: "test".to_string(),
        created_at: started_at,
        started_at: Some(started_at),
        updated_at: started_at,
        run_time: Some("PT42S".parse().unwrap()),
        status_message: None,
        source: None,
        execution_location: None,
        session_id: None,
        session_link: None,
        creator: Some(TaskPrincipalInfo {
            creator_type: "USER".to_string(),
            uid: "user-1".to_string(),
            display_name: Some("User 1".to_string()),
        }),
        executor: None,
        conversation_id: None,
        request_usage: Some(RequestUsage {
            inference_cost: Some(INFERENCE_COST),
            compute_cost: Some(COMPUTE_COST),
            platform_cost: Some(PLATFORM_COST),
        }),
        agent_config_snapshot: None,
        artifacts: vec![],
        is_sandbox_running: false,
        last_event_sequence: None,
        children: vec![],
    }
}

fn task_without_run_time_or_credits() -> AmbientAgentTask {
    let mut task = task_with_run_time_and_credits();
    task.started_at = None;
    task.run_time = None;
    task.request_usage = None;
    task
}

fn pr_artifact(branch: &str) -> Artifact {
    Artifact::PullRequest {
        url: format!("https://github.com/example/repo/pull/{branch}"),
        branch: branch.to_string(),
        repo: Some("example/repo".to_string()),
        number: None,
    }
}

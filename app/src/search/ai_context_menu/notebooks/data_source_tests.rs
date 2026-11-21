use std::sync::Arc;

use chrono::{Duration, Utc};
use cloud_object_client::MockObjectClient;
use settings::manager::SettingsManager;
use warpui::{App, SingletonEntity};

use crate::NetworkStatus;
use crate::auth::AuthStateProvider;
use crate::cloud_object::model::persistence::CloudModel;
use crate::cloud_object::model::view::CloudViewModel;
use crate::cloud_object::{Owner, Revision, ServerMetadata, ServerNotebook, ServerPermissions};
use crate::notebooks::CloudNotebookModel;
use crate::notebooks::manager::NotebookManager;
use crate::search::ai_context_menu::notebooks::data_source::NotebookDataSource;
use crate::search::data_source::Query;
use crate::search::mixer::SyncDataSource;
use crate::server::cloud_objects::update_manager::UpdateManager;
use crate::server::ids::{ServerId, SyncId};
use crate::server::server_api::ServerApiProvider;
use crate::server::server_api::team::MockTeamClient;
use crate::server::server_api::workspace::MockWorkspaceClient;
use crate::server::sync_queue::SyncQueue;
use crate::settings::AISettings;
use crate::system::SystemStats;
use crate::workspaces::team_tester::TeamTesterStatus;
use crate::workspaces::user_profiles::UserProfiles;
use crate::workspaces::user_workspaces::UserWorkspaces;

fn mock_server_notebook_with_revision(id: i64, title: &str, revision: Revision) -> ServerNotebook {
    ServerNotebook::new(
        SyncId::ServerId(id.into()),
        CloudNotebookModel {
            title: title.to_string(),
            data: format!("{title} content"),
            ai_document_id: None,
            conversation_id: None,
        },
        ServerMetadata {
            uid: ServerId::default(),
            revision,
            metadata_last_updated_ts: Utc::now().into(),
            trashed_ts: None,
            folder_id: None,
            is_welcome_object: false,
            creator_uid: None,
            last_editor_uid: None,
            current_editor_uid: None,
        },
        ServerPermissions {
            space: Owner::mock_current_user(),
            guests: Vec::new(),
            anyone_link_sharing: None,
            permissions_last_updated_ts: Utc::now().into(),
        },
    )
}

#[test]
fn test_multibyte_character_truncation() {
    // Test string with multibyte characters (emojis, accented chars)
    let test_content = "This is a test with emojis 🚀 and accented chars like café and naïve that should be truncated properly without panicking. This string is intentionally long to test the 200 character limit and ensure we don't slice in the middle of multibyte characters like 你好世界";

    let truncated = if test_content.len() > 200 {
        let result = test_content
            .char_indices()
            .take_while(|(i, _)| *i <= 197)
            .last()
            .map(|(i, c)| &test_content[..i + c.len_utf8()])
            .unwrap_or("");
        format!("{result}...")
    } else {
        test_content.to_string()
    };

    // Should not panic and should produce a valid string
    assert!(!truncated.is_empty());
    assert!(truncated.ends_with("..."));
    // The truncated string should be valid UTF-8
    assert!(std::str::from_utf8(truncated.as_bytes()).is_ok());
}

#[test]
fn test_truncation_with_boundary_at_multibyte_char() {
    // Create a string where byte 197 falls exactly in the middle of a multibyte character
    let mut test_content = "a".repeat(195); // 195 single-byte chars
    test_content.push('🚀'); // 4-byte emoji at positions 195-198
    test_content.push_str("more text after emoji");

    // This should not panic even though byte 197 is in the middle of the emoji
    let truncated = if test_content.len() > 200 {
        let result = test_content
            .char_indices()
            .take_while(|(i, _)| *i <= 197)
            .last()
            .map(|(i, c)| &test_content[..i + c.len_utf8()])
            .unwrap_or("");
        format!("{result}...")
    } else {
        test_content.to_string()
    };

    // Should not panic and should produce a valid string
    assert!(!truncated.is_empty());
    // The truncated string should be valid UTF-8
    assert!(std::str::from_utf8(truncated.as_bytes()).is_ok());
    // Should either include the full emoji or stop before it
    assert!(!truncated.contains("🚀") || truncated.contains("🚀..."));
}

#[test]
fn test_short_content_not_truncated() {
    let short_content = "This is a short string with emoji 🚀";

    let result = if short_content.len() > 200 {
        let truncated = short_content
            .char_indices()
            .take_while(|(i, _)| *i <= 197)
            .last()
            .map(|(i, c)| &short_content[..i + c.len_utf8()])
            .unwrap_or("");
        format!("{truncated}...")
    } else {
        short_content.to_string()
    };

    // Short content should not be truncated
    assert_eq!(result, short_content);
    assert!(!result.ends_with("..."));
}

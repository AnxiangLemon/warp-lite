//! Snapshot derivation and upload used by the shared handoff commit pipeline.

use std::sync::Arc;

use remote_server::proto::UploadHandoffSnapshotResponse;

use crate::server::server_api::ai::{AIClient, InitialSnapshotToken};

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// Determines whether the snapshot upload runs locally or delegates to a
/// remote SSH daemon.
///
/// Callers resolve this from `RemoteServerManager::host_request_handle` before
/// committing, keeping session-awareness out of the upload function itself.
pub enum SnapshotUploadTarget {
    /// Run `derive_touched_workspace` + `upload_snapshot_for_handoff` locally.
    Local {
        ai_client: Arc<dyn AIClient>,
        http: Arc<http_client::Client>,
    },
    /// Delegate to the remote server daemon via `UploadHandoffSnapshot` RPC.
    Remote {
        handle: remote_server::manager::HostRequestHandle,
    },
}

// ---------------------------------------------------------------------------
// Proto conversions
// ---------------------------------------------------------------------------

/// Convert a `Result<Option<InitialSnapshotToken>>` (from the daemon-side
/// gather+upload pipeline) into an `UploadHandoffSnapshotResponse` proto.
///
/// Used by `server_model.rs::handle_upload_handoff_snapshot` to build the
/// response without inline match boilerplate.
pub(crate) fn upload_result_to_proto(
    result: Result<Option<InitialSnapshotToken>, anyhow::Error>,
) -> UploadHandoffSnapshotResponse {
    match result {
        Ok(Some(token)) => UploadHandoffSnapshotResponse {
            initial_snapshot_token: Some(token.as_str().to_string()),
            success: true,
            error: None,
        },
        Ok(None) => UploadHandoffSnapshotResponse {
            initial_snapshot_token: None,
            success: true,
            error: None,
        },
        Err(e) => UploadHandoffSnapshotResponse {
            initial_snapshot_token: None,
            success: false,
            error: Some(format!("{e:#}")),
        },
    }
}

// ---------------------------------------------------------------------------
// Upload pipeline
// ---------------------------------------------------------------------------

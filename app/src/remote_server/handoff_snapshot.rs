//! Daemon-side handler for the `UploadHandoffSnapshot` RPC.
//!
//! When the client triggers a local-to-cloud handoff from a remote SSH session,
//! the daemon runs this module to gather git patches and orphan file contents
//! from the remote host's filesystem and upload them to GCS via the existing
//! [`upload_snapshot_for_handoff`] pipeline. Because the daemon IS on the remote
//! host, all filesystem and git operations are genuinely local — no SSH
//! tunneling overhead.

use std::sync::Arc;

use anyhow::Result;
use warp_util::standardized_path::StandardizedPath;

use crate::server::server_api::ai::{AIClient, InitialSnapshotToken};

pub(crate) async fn gather_and_upload_handoff_snapshot(
    paths: Vec<StandardizedPath>,
    ai_client: Arc<dyn AIClient>,
    http: &http_client::Client,
) -> Result<Option<InitialSnapshotToken>> {
    let _ = (paths, ai_client, http);
    anyhow::bail!("Cloud agent snapshot upload is unavailable in this build")
}

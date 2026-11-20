mod collector;
mod context;
pub mod context_provider;
mod events;
mod macros;
pub mod rudder_message;
pub mod secret_redaction;

use std::path::Path;

use anyhow::Result;
pub use collector::*;
pub use context::telemetry_context;
pub use events::*;

use crate::auth::UserUid;
use crate::settings::PrivacySettingsSnapshot;

/// Removes all telemetry events from the app telemetry event queue.
pub fn clear_event_queue() {
    let _ = warpui::telemetry::flush_events();
}

pub struct TelemetryApi {}

impl Default for TelemetryApi {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryApi {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn flush_events(&self, settings_snapshot: PrivacySettingsSnapshot) -> Result<usize> {
        let _ = settings_snapshot;
        Err(crate::server::CloudServicesUnavailable.into())
    }

    pub async fn flush_persisted_events_to_rudder(
        &self,
        path: &Path,
        settings_snapshot: PrivacySettingsSnapshot,
    ) -> Result<()> {
        let _ = (path, settings_snapshot);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    pub fn flush_and_persist_events(
        &self,
        max_event_count: usize,
        settings_snapshot: PrivacySettingsSnapshot,
    ) -> Result<()> {
        let _ = (max_event_count, settings_snapshot);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    pub async fn send_telemetry_event(
        &self,
        user_id: Option<UserUid>,
        anonymous_id: String,
        event: impl warp_core::telemetry::TelemetryEvent,
        settings_snapshot: PrivacySettingsSnapshot,
    ) -> Result<()> {
        let _ = (user_id, anonymous_id, event, settings_snapshot);
        Err(crate::server::CloudServicesUnavailable.into())
    }
}

#[cfg(test)]
#[path = "offline_tests.rs"]
mod offline_tests;

use std::sync::Arc;

use warpui::{Entity, ModelContext, SingletonEntity};

use super::clear_event_queue;
use crate::server::server_api::ServerApi;

/// App singleton responsible for scheduling periodic background tasks for sending batches of
/// telemetry events to Rudderstack.  This model respects the user's telemetry enablement setting.
pub struct TelemetryCollector {
    server_api: Option<Arc<ServerApi>>,
}

impl TelemetryCollector {
    /// Pass `None` to disable telemetry scheduling and shutdown persistence.
    pub fn new(server_api: Option<Arc<ServerApi>>) -> Self {
        {
            drop(server_api);
            Self { server_api: None }
        }
    }

    /// Flushes telemetry events when the app is shutting down.
    ///
    /// Depending on the app's execution mode, this will either:
    /// * Write events to disk, for sending on the next app startup
    /// * Synchronously send events to rudderstack
    pub fn flush_telemetry_events_for_shutdown(&self, ctx: &mut ModelContext<TelemetryCollector>) {
        {
            let _ = ctx;
            debug_assert!(self.server_api.is_none());
            clear_event_queue();
        }
    }
}

impl Entity for TelemetryCollector {
    type Event = ();
}

impl SingletonEntity for TelemetryCollector {}

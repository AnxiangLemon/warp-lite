use std::sync::Arc;
use std::time::Duration;

use async_channel::Sender;
use futures_util::stream::AbortHandle;
use instant::Instant;
use warpui::{Entity, SingletonEntity};

use crate::server::server_api::object::ObjectClient;

lazy_static::lazy_static! {
    /// Between successful websocket connections, we ensured at least this amount of time
    /// has elapsed so that we aren't spamming the websocket server (e.g. if connections are being
    /// closed quickly for any reason).
    static ref WAIT_PERIOD_BETWEEN_SUCCESSFUL_RECONNECTS: Duration = Duration::from_secs(30);
}

pub enum ListenerEvent {}

/// The Listener is responsible for listening to updates from
/// the server for cloud-object related things (e.g. a notebook was changed,
/// or edit access was taken for a workflow, etc.)
pub struct Listener {
    cloud_objects_client: Arc<dyn ObjectClient>,
    /// Since we only want to start websocket connections if we know the user is
    /// on a team or has access to cloud objects, we keep track of whether
    /// or not we should be subscribing for updates. Once we start websockets, we don't stop
    /// so that the user gets a snappier experience once they start using Warp Drive.
    should_subscribe_to_updates: bool,
    /// Abort handle for the (retried) future that resolves when the subscription is done.
    current_subscription_abort_handle: Option<AbortHandle>,
    /// Channel that we send a message over each time we've successfully established a subscription.
    subscription_ready_tx: Sender<()>,
    /// The time at which the last websocket disconnection occurred. `None` if no disconnection
    /// has occurred yet (i.e., this is the first connection attempt).
    last_disconnected_at: Option<Instant>,
    /// Abort handle for a pending delayed refresh spawned after a long reconnection. Tracked so
    /// that it can be cancelled if the websocket disconnects again before the refresh fires.
    pending_refresh_abort_handle: Option<AbortHandle>,
}

impl Listener {
    #[allow(dead_code)]
    pub fn has_current_subscription_abort_handle(&self) -> bool {
        self.current_subscription_abort_handle.is_some()
    }
}

impl Entity for Listener {
    type Event = ListenerEvent;
}

impl SingletonEntity for Listener {}

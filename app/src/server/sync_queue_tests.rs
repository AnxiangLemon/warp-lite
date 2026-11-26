use std::collections::HashSet;
use std::ops::Index;

use warpui::{App, Entity};

use super::QueueDependency;
use crate::NetworkStatus;
use crate::server::ids::ClientId;
use crate::server::server_api::ServerApiProvider;
use crate::server::sync_queue::{QueueItemId, SyncQueueEvent};
use crate::system::SystemStats;

#[derive(Default)]
struct Events(Vec<SyncQueueEvent>);

impl Entity for Events {
    type Event = ();
}

impl Index<usize> for Events {
    type Output = SyncQueueEvent;

    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}

fn initialize_app(app: &mut App) {
    app.add_singleton_model(|_| ServerApiProvider::new_for_test());
    app.add_singleton_model(|_| NetworkStatus::new());
    app.add_singleton_model(|_| SystemStats::new());
}

fn queue_item_dependencies<const N: usize>(
    queue_item_ids: [QueueItemId; N],
) -> HashSet<QueueDependency> {
    queue_item_ids
        .into_iter()
        .map(QueueDependency::QueueItem)
        .collect()
}

fn bulk_create_dependency(queue_item_id: QueueItemId, client_id: ClientId) -> QueueDependency {
    QueueDependency::BulkCreateGenericStringObject {
        queue_item_id,
        client_id,
    }
}

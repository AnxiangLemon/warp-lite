use std::collections::HashMap;
use std::sync::mpsc::Receiver;

use cloud_object_client::MockObjectClient;
use warpui::ModelHandle;

use super::update_manager::UpdateManager;
use crate::cloud_object::model::persistence::CloudModelEvent;
use crate::persistence::ModelEvent;

/// The size of the bounded channel that we use to queue persistence/sqlite-related events.
const CHANNEL_SIZE: usize = 128;

pub struct UpdateManagerStruct {
    pub update_manager: ModelHandle<UpdateManager>,
    pub receiver: Receiver<ModelEvent>,
    pub cloud_model_events: async_channel::Receiver<CloudModelEvent>,
}

/// Creates a baseline [`MockObjectClient`] with common mocks like:
/// * The logged-in user
/// * Background polling for updated objects
pub fn mock_server_api() -> MockObjectClient {
    let mut mock_object_client = MockObjectClient::new();
    // Mock *failures* for background fetches. This prevents `UpdateManager` clearing out any
    // objects that tests manually add to `CloudModel`.
    mock_object_client
        .expect_fetch_changed_objects()
        .returning(|_, _| Err(anyhow::anyhow!("Ignoring background refresh in tests")));
    // Mock environment timestamps fetch - return empty by default.
    mock_object_client
        .expect_fetch_environment_last_task_run_timestamps()
        .returning(|| Ok(HashMap::new()));
    mock_object_client
}

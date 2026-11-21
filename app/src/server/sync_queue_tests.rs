use std::collections::HashSet;
use std::ops::Index;
use std::sync::Arc;

use anyhow::anyhow;
use chrono::{DateTime, Duration, Utc};
use cloud_object_client::MockObjectClient;
use cloud_objects::cloud_object::ServerPermissions;
use firebase::FirebaseError;
use itertools::Itertools;
use warpui::r#async::Timer;
use warpui::{App, Entity, ModelHandle, SingletonEntity};

use super::QueueDependency;
use crate::ai::facts::{AIFact, AIMemory, CloudAIFactModel};
use crate::cloud_object::model::actions::{
    ObjectAction, ObjectActionHistory, ObjectActionSubtype, ObjectActionType,
};
use crate::cloud_object::model::generic_string_model::GenericStringObjectId;
use crate::cloud_object::{
    CloudModelType, CloudObjectEventEntrypoint, CreateCloudObjectResult, CreatedCloudObject,
    GenericStringObjectFormat, JsonObjectType, ObjectIdType, ObjectType, Owner, Revision,
    RevisionAndLastEditor, ServerCreationInfo, UpdateCloudObjectResult,
};
use crate::drive::CloudObjectTypeAndId;
use crate::notebooks::{CloudNotebookModel, NotebookId};
use crate::server::cloud_objects::update_manager::InitiatedBy;
use crate::server::ids::{ClientId, HashableId, ServerId, ServerIdAndType, SyncId};
use crate::server::server_api::ServerApiProvider;
use crate::server::server_api::auth::UserAuthenticationError;
use crate::server::sync_queue::{
    CreationFailureReason, GenericStringObjectToCreate, QueueItem, QueueItemId, SerializedModel,
    SyncQueueEvent,
};
use crate::system::SystemStats;
use crate::workflows::CloudWorkflowModel;
use crate::workflows::workflow::{Argument, ArgumentType, Workflow};
use crate::{NetworkStatus, SyncQueue};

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

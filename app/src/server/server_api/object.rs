use std::collections::HashMap;

use async_trait::async_trait;
pub use cloud_object_client::{GuestIdentifier, ObjectClient};
use warp_errors::report_error;

use crate::cloud_object::model::generic_string_model::{
    GenericStringModel, GenericStringObjectId, Serializer, StringModel,
};
use crate::cloud_object::{
    GenericCloudObject, GenericServerObject, GenericStringObjectFormat, ServerObject,
    TryFromGql as _,
};
use crate::server::ids::ServerId;
use crate::server::server_api::ServerApi;

/// Parse the serialized model for a GSO and add it to the format-specific entry in `map`,
/// or report an error if parsing fails.
fn parse_server_gso<T, S>(
    map: &mut HashMap<GenericStringObjectFormat, Vec<Box<dyn ServerObject>>>,
    format: GenericStringObjectFormat,
    gso: warp_graphql::generic_string_object::GenericStringObject,
) where
    T: StringModel<
        CloudObjectType = GenericCloudObject<GenericStringObjectId, GenericStringModel<T, S>>,
    >,
    S: Serializer<T>,
{
    let uid = ServerId::from_string_lossy(gso.metadata.uid.inner());
    match GenericServerObject::<GenericStringObjectId, GenericStringModel<T, S>>::try_from_gql(gso)
    {
        Ok(object) => {
            map.entry(format).or_default().push(Box::new(object));
        }
        Err(err) => report_error!(err.context(format!("Failed to convert {format:?} {uid}"))),
    }
}

#[async_trait]
impl ObjectClient for ServerApi {}

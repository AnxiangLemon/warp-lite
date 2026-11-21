use async_trait::async_trait;
pub use cloud_object_client::ObjectClient;

use crate::server::server_api::ServerApi;

#[async_trait]
impl ObjectClient for ServerApi {}

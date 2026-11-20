use async_trait::async_trait;
pub use warp_managed_secrets::client::ManagedSecretsClient;

use super::ServerApi;

#[async_trait]
impl ManagedSecretsClient for ServerApi {}

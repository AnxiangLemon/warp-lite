// We don't resolve managed MCPs from agent run CLI flows on WASM, so this code is unused there.

use anyhow::Result;
use async_trait::async_trait;
#[cfg(test)]
use mockall::automock;
use warp_graphql::mutations::create_managed_mcp_client_config::CreateManagedMcpClientConfigOutput;

use super::ServerApi;

#[cfg_attr(test, automock)]
#[async_trait]
pub trait ManagedMcpClient: 'static + Send + Sync {
    /// `uid` is a managed MCP server UUID or a well-known integration id
    /// (e.g. "linear") — the GraphQL input is an opaque `ID!`.
    async fn create_managed_mcp_client_config(
        &self,
        uid: String,
    ) -> Result<CreateManagedMcpClientConfigOutput> {
        let _ = uid;
        Err(crate::server::CloudServicesUnavailable.into())
    }
}

#[async_trait]
impl ManagedMcpClient for ServerApi {}

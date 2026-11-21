use anyhow::Result;
use async_trait::async_trait;
#[cfg(test)]
use mockall::automock;
use warp_graphql::queries::get_runners::{Runner, RunnerSortBy};

use super::ServerApi;

/// Client for the Factory GraphQL surface (runner CRUD).
#[cfg_attr(test, automock)]
#[async_trait]
pub trait FactoryClient: 'static + Send + Sync {
    /// Fetch all runners visible to the caller, optionally sorted.
    async fn get_runners(&self, sort_by: Option<RunnerSortBy>) -> Result<Vec<Runner>> {
        let _ = sort_by;
        Err(crate::server::CloudServicesUnavailable.into())
    }
}

#[async_trait]
impl FactoryClient for ServerApi {}

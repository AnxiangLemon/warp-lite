use anyhow::Result;
use async_trait::async_trait;
#[cfg(test)]
use mockall::automock;
use warp_graphql::mutations::upsert_runner::UpsertRunnerInput;
use warp_graphql::queries::get_runners::{Runner, RunnerSortBy};

use super::ServerApi;

/// The result of upserting a runner: the resulting [`Runner`] plus whether the
/// operation updated an existing runner (vs. creating a new one).
// `upsert_runner`/`delete_runner` back CLI commands that aren't built for wasm, so
// this type is unused there while `get_runners` still powers the runner picker.
pub struct UpsertedRunner {
    pub runner: Runner,
    pub is_update: bool,
}

/// Client for the Factory GraphQL surface (runner CRUD).
#[cfg_attr(test, automock)]
#[async_trait]
pub trait FactoryClient: 'static + Send + Sync {
    /// Fetch all runners visible to the caller, optionally sorted.
    async fn get_runners(&self, sort_by: Option<RunnerSortBy>) -> Result<Vec<Runner>> {
        let _ = sort_by;
        Err(crate::server::CloudServicesUnavailable.into())
    }

    /// Create or update a runner. `input.uid` is `None` for a create and
    /// `Some(_)` for an update; this single method backs both CLI commands.
    async fn upsert_runner(&self, input: UpsertRunnerInput) -> Result<UpsertedRunner> {
        let _ = input;
        Err(crate::server::CloudServicesUnavailable.into())
    }

    /// Delete a runner by UID, returning the deleted UID on success.
    async fn delete_runner(&self, uid: String) -> Result<String> {
        let _ = uid;
        Err(crate::server::CloudServicesUnavailable.into())
    }
}

#[async_trait]
impl FactoryClient for ServerApi {}

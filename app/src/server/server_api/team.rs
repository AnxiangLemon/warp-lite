use anyhow::Result;
use async_trait::async_trait;
#[cfg(test)]
use mockall::{automock, predicate::*};

use super::ServerApi;
use crate::auth::UserUid;
use crate::cloud_object::CloudObjectEventEntrypoint;
use crate::server::ids::ServerId;
use crate::workspaces::team::{DiscoverableTeam, MembershipRole};
use crate::workspaces::user_workspaces::{CreateTeamResponse, WorkspacesMetadataWithPricing};

#[cfg_attr(test, automock)]
#[async_trait]
pub trait TeamClient: 'static + Send + Sync {
    async fn workspaces_metadata(&self) -> Result<WorkspacesMetadataWithPricing> {
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn add_invite_link_domain_restriction(
        &self,
        team_uid: ServerId,
        domain: String,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (team_uid, domain);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn delete_invite_link_domain_restriction(
        &self,
        team_uid: ServerId,
        domain_uid: ServerId,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (team_uid, domain_uid);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    /// Creates a team and returns the result from the server with the newly created team.
    async fn create_team(
        &self,
        name: String,
        entrypoint: CloudObjectEventEntrypoint,
        discoverable: Option<bool>,
    ) -> Result<CreateTeamResponse> {
        let _ = (name, entrypoint, discoverable);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    /// Removes the user from the selected team and returns a list of all teams that a user is
    /// still a member of (including updated team members).
    async fn remove_user_from_team(
        &self,
        user_uid: UserUid,
        team_uid: ServerId,
        entrypoint: CloudObjectEventEntrypoint,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (user_uid, team_uid, entrypoint);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    /// Removes the _current_ user from the team (user leaving the team) and returns the list of
    /// all teams that the current user is still a member of.
    async fn leave_team(
        &self,
        user_uid: UserUid,
        team_uid: ServerId,
        entrypoint: CloudObjectEventEntrypoint,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (user_uid, team_uid, entrypoint);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn join_team_with_team_discovery(
        &self,
        team_uid: ServerId,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = team_uid;
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn send_team_invite_email(
        &self,
        team_uid: ServerId,
        email: String,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (team_uid, email);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn delete_team_invite(
        &self,
        team_uid: ServerId,
        email: String,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (team_uid, email);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn get_discoverable_teams(&self) -> Result<Vec<DiscoverableTeam>> {
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn rename_team(
        &self,
        new_name: String,
        team_uid: ServerId,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (new_name, team_uid);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn reset_invite_links(
        &self,
        team_uid: ServerId,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = team_uid;
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn set_is_invite_link_enabled(
        &self,
        team_uid: ServerId,
        new_value: bool,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (team_uid, new_value);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn set_team_discoverability(
        &self,
        team_uid: ServerId,
        discoverable: bool,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (team_uid, discoverable);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn transfer_team_ownership(
        &self,
        new_owner_email: String,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = new_owner_email;
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn set_team_member_role(
        &self,
        user_uid: UserUid,
        team_uid: ServerId,
        role: MembershipRole,
    ) -> Result<WorkspacesMetadataWithPricing> {
        let _ = (user_uid, team_uid, role);
        Err(crate::server::CloudServicesUnavailable.into())
    }
}

#[async_trait]
impl TeamClient for ServerApi {}

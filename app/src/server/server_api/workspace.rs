use anyhow::Result;
use async_trait::async_trait;
#[cfg(test)]
use mockall::{automock, predicate::*};

use super::ServerApi;
use crate::server::ids::ServerId;
use crate::workspaces::user_workspaces::WorkspacesMetadataResponse;
use crate::workspaces::workspace::AiOverages;

/// Outcome of a successful `purchaseAddonCredits` mutation. Mirrors the
/// server's `PurchaseAddonCreditsResult` union members one-to-one.
pub enum PurchaseAddonCreditsOutcome {
    /// The saved payment method was charged synchronously and credits were
    /// granted immediately. Carries refreshed workspace metadata.
    Completed(Box<WorkspacesMetadataResponse>),
    /// There was no saved payment method to charge. The user must complete
    /// the purchase in the browser at `checkout_url`; credits are granted
    /// via webhook shortly after checkout completes.
    CheckoutRequired { checkout_url: String },
}

#[cfg_attr(test, automock)]
#[async_trait]
pub trait WorkspaceClient: 'static + Send + Sync {
    async fn generate_stripe_billing_portal_link(&self, team_uid: ServerId) -> Result<String> {
        let _ = team_uid;
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn update_usage_based_pricing_settings(
        &self,
        team_uid: ServerId,
        usage_based_pricing_enabled: bool,
        max_monthly_spend_cents: Option<u32>,
    ) -> Result<WorkspacesMetadataResponse> {
        let _ = (
            team_uid,
            usage_based_pricing_enabled,
            max_monthly_spend_cents,
        );
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn refresh_ai_overages(&self) -> Result<AiOverages> {
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn purchase_addon_credits(
        &self,
        team_uid: Option<ServerId>,
        credits: i32,
    ) -> Result<PurchaseAddonCreditsOutcome> {
        let _ = (team_uid, credits);
        Err(crate::server::CloudServicesUnavailable.into())
    }

    async fn update_addon_credits_settings(
        &self,
        team_uid: ServerId,
        auto_reload_enabled: Option<bool>,
        max_monthly_spend_cents: Option<i32>,
        selected_auto_reload_credit_denomination: Option<i32>,
    ) -> Result<WorkspacesMetadataResponse> {
        let _ = (
            team_uid,
            auto_reload_enabled,
            max_monthly_spend_cents,
            selected_auto_reload_credit_denomination,
        );
        Err(crate::server::CloudServicesUnavailable.into())
    }
}

#[async_trait]
impl WorkspaceClient for ServerApi {}

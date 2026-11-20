use anyhow::Result;
use async_trait::async_trait;
#[cfg(test)]
use mockall::{automock, predicate::*};

use super::ServerApi;

/// Referral information for the logged-in user
pub struct ReferralInfo {
    /// Shareable URL that the user can use to invite friends
    pub url: String,
    /// The underlying referral code associated with the user
    pub code: String,
    /// Number of other users who have signed up with this user's referral code
    pub number_claimed: usize,
    /// Whether the user has been referred by another user
    pub is_referred: bool,
}

#[cfg_attr(test, automock)]
#[async_trait]
pub trait ReferralsClient: 'static + Send + Sync {
    /// Gets the user's referral information.
    async fn get_referral_info(&self) -> Result<ReferralInfo> {
        Err(crate::server::CloudServicesUnavailable.into())
    }

    /// Send one or more email invites.
    async fn send_invite(&self, emails: Vec<String>) -> Result<Vec<String>> {
        let _ = emails;
        Err(crate::server::CloudServicesUnavailable.into())
    }
}

#[async_trait]
impl ReferralsClient for ServerApi {}

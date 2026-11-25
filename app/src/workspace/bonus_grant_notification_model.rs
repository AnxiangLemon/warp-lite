use std::collections::HashSet;

use chrono::{Duration, Utc};
use warp_core::settings::Setting;
use warpui::{Entity, ModelContext, SingletonEntity};

use crate::ai::request_usage_model::{
    AIRequestUsageModel, AIRequestUsageModelEvent, BonusGrant, BonusGrantScope,
};
use crate::terminal::general_settings::GeneralSettings;

use serde::{Deserialize, Serialize};
use warpui::{AppContext, SingletonEntity};

use crate::features::FeatureFlag;
use crate::ui_components::icons::Icon;
use crate::workspace::tab_settings::TabSettings;

/// A configurable item in the vertical tabs header toolbar.
///
/// Each variant represents a panel toggle button that can be placed on either
/// the left or right side of the toolbar. The side determines which side of the
/// main content area the panel opens on.
#[derive(
    Clone,
    Debug,
    Eq,
    PartialEq,
    Hash,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
    settings_value::SettingsValue,
)]
#[schemars(rename_all = "snake_case")]
pub enum HeaderToolbarItemKind {
    TabsPanel,
    ToolsPanel,
    AgentManagement,
    CodeReview,
    NotificationsMailbox,
}

impl HeaderToolbarItemKind {
    pub fn display_label(&self) -> &'static str {
        match self {
            Self::TabsPanel => "标签页面板",
            Self::ToolsPanel => "工具面板",
            Self::AgentManagement => "Agent 管理",
            Self::CodeReview => "代码审阅",
            Self::NotificationsMailbox => "通知",
        }
    }

    pub fn icon(&self) -> Icon {
        match self {
            Self::TabsPanel => Icon::Menu,
            Self::ToolsPanel => Icon::Tool2,
            Self::AgentManagement => Icon::Grid,
            Self::CodeReview => Icon::Diff,
            Self::NotificationsMailbox => Icon::Inbox,
        }
    }

    pub fn is_supported(&self, app: &AppContext) -> bool {
        *self == Self::TabsPanel
            && FeatureFlag::VerticalTabs.is_enabled()
            && *TabSettings::as_ref(app).use_vertical_tabs
    }

    /// Whether this item opens a side panel (as opposed to replacing the content
    /// area or opening a popover).
    pub fn is_panel(&self) -> bool {
        matches!(self, Self::TabsPanel | Self::ToolsPanel | Self::CodeReview)
    }

    pub fn default_left() -> Vec<Self> {
        vec![Self::TabsPanel, Self::ToolsPanel, Self::AgentManagement]
    }

    pub fn default_right() -> Vec<Self> {
        vec![Self::CodeReview, Self::NotificationsMailbox]
    }

    /// All toolbar item variants (availability filtering is done at the call site).
    pub fn all_items() -> Vec<Self> {
        vec![
            Self::TabsPanel,
            Self::ToolsPanel,
            Self::AgentManagement,
            Self::CodeReview,
            Self::NotificationsMailbox,
        ]
    }
}

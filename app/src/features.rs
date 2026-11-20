use std::collections::HashSet;

pub use warp_core::features::*;

pub const IS_LITE_BUILD: bool = true;

/// Mark all features which should be enabled on the current channel as enabled.
/// This sets global feature flag state and should never be called in a unit test.
pub fn init_feature_flags() {
    for flag in enabled_features() {
        flag.set_enabled(true);
    }
    mark_initialized();
}

/// Returns all feature flags which should be enabled in the current channel.
fn enabled_features() -> HashSet<FeatureFlag> {
    HashSet::from([
        FeatureFlag::ShellSelector,
        FeatureFlag::GroupedTabs,
        FeatureFlag::VerticalTabs,
        FeatureFlag::PinnedTabs,
        FeatureFlag::TabConfigs,
        FeatureFlag::DragTabsToWindows,
        FeatureFlag::ImeMarkedText,
        FeatureFlag::MSYS2Shells,
        FeatureFlag::SettingsFile,
        FeatureFlag::MinimalistUI,
        FeatureFlag::TabCloseButtonOnLeft,
        FeatureFlag::OscHyperlinks,
        FeatureFlag::ResizeFix,
        FeatureFlag::Ligatures,
        FeatureFlag::RectSelection,
        FeatureFlag::SkipFirebaseAnonymousUser,
    ])
}

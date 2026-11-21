use crate::settings_view::{SettingsSection, custom_model_routers_widget_id};
use crate::ui_components::icons::Icon;

/// Identifies a single feature announced through the reusable feature-intro
/// popover. The string form ([`FeatureIntroId::as_key`]) is the persisted
/// "seen" key, so it must remain stable across releases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureIntroId {
    CustomModelRouter,
}

impl FeatureIntroId {
    /// The stable key used to record that this feature intro has been seen.
    pub fn as_key(self) -> &'static str {
        match self {
            FeatureIntroId::CustomModelRouter => "custom_model_router",
        }
    }
}

#[derive(Clone, Copy)]
pub enum FeatureIntroCtaTarget {
    SettingsWidget {
        page: SettingsSection,
        widget_id: fn() -> &'static str,
    },
}
/// A data-driven description of a single feature-intro popover. New feature
/// announcements are added by appending an entry to [`FEATURE_INTROS`]; no new
/// view, model, settings, or workspace wiring is required.
pub struct FeatureIntro {
    /// Stable identifier; also the persisted "seen" key.
    pub id: FeatureIntroId,
    /// Bundled hero image shown at the top of the card.
    pub hero_image_path: &'static str,
    /// Optional metadata label rendered above the title (e.g. "NEW").
    pub badge: Option<&'static str>,
    pub title: &'static str,
    pub description: &'static str,
    /// Optional icon rendered to the left of the description.
    pub description_icon: Option<Icon>,
    /// Label for the primary call-to-action button.
    pub cta_label: &'static str,
    /// Destination opened when the user clicks the call-to-action. `None`
    /// simply dismisses the popover.
    pub cta_target: Option<FeatureIntroCtaTarget>,
}

/// The registry of feature-intro popovers, in priority order. On startup the
/// first entry whose id has not yet been seen is shown.
pub const FEATURE_INTROS: &[FeatureIntro] = &[FeatureIntro {
    id: FeatureIntroId::CustomModelRouter,
    hero_image_path: "async/png/onboarding/custom_model_router_intro_banner.png",
    badge: Some("NEW"),
    title: "Build a custom model router for the Warp Agent.",
    description: "Custom routers can be complexity-based, where tasks are routed based on how difficult they are, or rule-based, where they are routed based on a set of natural language prompts.",
    description_icon: Some(Icon::Compass),
    cta_label: "Get started",
    cta_target: Some(FeatureIntroCtaTarget::SettingsWidget {
        page: SettingsSection::WarpAgent,
        widget_id: custom_model_routers_widget_id,
    }),
}];

use serde_json::{Value, json};
use strum_macros::{EnumDiscriminants, EnumIter};
use warp_core::telemetry::{EnablementState, TelemetryEvent, TelemetryEventDesc};
use warpui::Element;

/// Which surface opened the modal. Selects the copy and disambiguates telemetry;
/// the layout and CTAs are identical across variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeAiRemovalModalVariant {
    /// One-time notice shown to Free users when Warp-provided AI is removed from their plan.
    Notice,
    /// Shown on demand when a Free user activates Prompt Suggestions while out of credits.
    PromptSuggestions,
}

impl FreeAiRemovalModalVariant {
    fn as_str(self) -> &'static str {
        match self {
            Self::Notice => "notice",
            Self::PromptSuggestions => "prompt_suggestions",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum FreeAiRemovalModalCta {
    SetUpByok,
    Upgrade,
}

impl FreeAiRemovalModalCta {
    fn as_str(&self) -> &'static str {
        match self {
            Self::SetUpByok => "set_up_byok",
            Self::Upgrade => "upgrade",
        }
    }
}

#[derive(Debug, EnumDiscriminants)]
#[strum_discriminants(derive(EnumIter))]
pub enum FreeAiRemovalModalTelemetryEvent {
    Shown {
        variant: FreeAiRemovalModalVariant,
    },
    Dismissed {
        variant: FreeAiRemovalModalVariant,
    },
    CtaClicked {
        variant: FreeAiRemovalModalVariant,
        cta: FreeAiRemovalModalCta,
    },
}

impl TelemetryEvent for FreeAiRemovalModalTelemetryEvent {
    fn name(&self) -> &'static str {
        FreeAiRemovalModalTelemetryEventDiscriminants::from(self).name()
    }

    fn payload(&self) -> Option<Value> {
        match self {
            Self::Shown { variant } | Self::Dismissed { variant } => Some(json!({
                "variant": variant.as_str(),
            })),
            Self::CtaClicked { variant, cta } => Some(json!({
                "variant": variant.as_str(),
                "cta": cta.as_str(),
            })),
        }
    }

    fn description(&self) -> &'static str {
        FreeAiRemovalModalTelemetryEventDiscriminants::from(self).description()
    }

    fn enablement_state(&self) -> EnablementState {
        FreeAiRemovalModalTelemetryEventDiscriminants::from(self).enablement_state()
    }

    fn contains_ugc(&self) -> bool {
        match self {
            Self::Shown { .. } | Self::Dismissed { .. } | Self::CtaClicked { .. } => false,
        }
    }

    fn event_descs() -> impl Iterator<Item = Box<dyn TelemetryEventDesc>> {
        warp_core::telemetry::enum_events::<Self>()
    }
}

impl TelemetryEventDesc for FreeAiRemovalModalTelemetryEventDiscriminants {
    fn name(&self) -> &'static str {
        match self {
            Self::Shown => "FreeAiRemovalModal.Shown",
            Self::Dismissed => "FreeAiRemovalModal.Dismissed",
            Self::CtaClicked => "FreeAiRemovalModal.CtaClicked",
        }
    }

    fn description(&self) -> &'static str {
        match self {
            Self::Shown => "The free AI removal notice modal was shown to the user",
            Self::Dismissed => "The user dismissed the free AI removal notice modal",
            Self::CtaClicked => "The user clicked a CTA in the free AI removal notice modal",
        }
    }

    fn enablement_state(&self) -> EnablementState {
        match self {
            Self::Shown | Self::Dismissed | Self::CtaClicked => EnablementState::Always,
        }
    }
}

warp_core::register_telemetry_event!(FreeAiRemovalModalTelemetryEvent);

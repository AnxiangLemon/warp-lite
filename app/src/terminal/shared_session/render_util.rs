use pathfinder_color::ColorU;
use warpui::elements::{ChildAnchor, ParentAnchor};

use crate::appearance::Appearance;

pub fn shared_session_indicator_color(appearance: &Appearance) -> ColorU {
    appearance.theme().terminal_colors().normal.red.into()
}

/// Diameter including the border
pub const SHARED_SESSION_AVATAR_DIAMETER: f32 = 20.;
pub const SHARED_SESSION_AVATAR_EXECUTOR_DIAMETER: f32 = 16.;

/// Struct containing just fields from a shared-session participant needed for rendering the avatar,
/// to avoid unnecessary cloning of the other fields in the participant.
#[derive(Clone)]
pub struct ParticipantAvatarParams {
    pub display_name: String,
    pub image_url: Option<String>,
    pub participant_color: ColorU,
    pub is_muted: bool,
    pub tooltip_parent_anchor: ParentAnchor,
    pub tooltip_child_anchor: ChildAnchor,
}

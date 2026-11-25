use pathfinder_color::ColorU;
use warpui::elements::{ChildAnchor, ParentAnchor};

use crate::appearance::Appearance;

pub fn shared_session_indicator_color(appearance: &Appearance) -> ColorU {
    appearance.theme().terminal_colors().normal.red.into()
}

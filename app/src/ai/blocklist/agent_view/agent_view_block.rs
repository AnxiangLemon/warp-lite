use pathfinder_color::ColorU;
use settings::Setting;
use warp_core::ui::appearance::Appearance;
use warpui::elements::Container;
use warpui::prelude::{Border, CornerRadius, Radius};
use warpui::{Element, EntityId};

use super::AgentViewEntryOrigin;

pub fn get_agent_view_entry_block_position_id(view_id: EntityId) -> String {
    format!("agent_view_entry_block_{view_id}")
}

pub fn render_block_container(
    origin: AgentViewEntryOrigin,
    content: Box<dyn Element>,
    background: ColorU,
    appearance: &Appearance,
    are_block_dividers_enabled: bool,
) -> Box<dyn Element> {
    let border = if are_block_dividers_enabled {
        Border::top(1.).with_border_fill(appearance.theme().outline())
    } else {
        Border::new(1.)
            .with_sides(true, false, true, false)
            .with_border_fill(appearance.theme().outline())
    };

    let mut container = Container::new(content).with_background(background);

    if matches!(origin, AgentViewEntryOrigin::LongRunningCommand) {
        container = container
            .with_uniform_padding(12.)
            .with_horizontal_margin(16.)
            .with_margin_bottom(16.)
            .with_margin_top(8.)
            .with_corner_radius(CornerRadius::with_all(Radius::Pixels(4.)));
    } else {
        container = container
            .with_horizontal_padding(20.)
            .with_vertical_padding(18.)
            .with_border(border);
    }

    container.finish()
}

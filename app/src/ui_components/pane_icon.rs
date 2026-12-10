use warp_core::ui::icons::Icon;
use warp_core::ui::theme::color::internal_colors;
use warp_core::ui::theme::{Fill, WarpTheme};
use warpui::elements::{ConstrainedBox, Container, CornerRadius, Element, Radius};

pub(crate) struct PaneIcon {
    pub(crate) icon: Icon,
    pub(crate) icon_color: Fill,
}

pub(crate) fn render_pane_icon(
    PaneIcon { icon, icon_color }: PaneIcon,
    size: f32,
    theme: &WarpTheme,
) -> Box<dyn Element> {
    let glyph_size = size * (16. / 24.);
    let icon = ConstrainedBox::new(icon.to_warpui_icon(icon_color).finish())
        .with_width(glyph_size)
        .with_height(glyph_size)
        .finish();
    Container::new(icon)
        .with_uniform_padding((size - glyph_size) / 2.)
        .with_background(internal_colors::fg_overlay_2(theme))
        .with_corner_radius(CornerRadius::with_all(Radius::Pixels(size / 2.)))
        .finish()
}

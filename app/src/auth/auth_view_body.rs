use lazy_static::lazy_static;
use warpui::color::ColorU;
use warpui::elements::Fill;

use crate::themes::theme::Fill as ThemeFill;
use crate::util::color::lighten;

lazy_static! {
    static ref BODY_TEXT_COLOR: ColorU = ColorU::new(157, 157, 157, 255);
    static ref HOVERED_BODY_TEXT_COLOR: ColorU = lighten(*BODY_TEXT_COLOR);
    static ref AUTH_TOKEN_INPUT_BACKGROUND: Fill = ColorU::white().into();
    static ref AUTH_TOKEN_INPUT_TEXT_COLOR: ThemeFill = ThemeFill::Solid(ColorU::black());
    static ref AUTH_TOKEN_INPUT_TEXT_DISABLED: ThemeFill =
        AUTH_TOKEN_INPUT_TEXT_COLOR.with_opacity(20);
    static ref AUTH_TOKEN_INPUT_TEXT_HINT: ThemeFill = AUTH_TOKEN_INPUT_TEXT_COLOR.with_opacity(40);
}

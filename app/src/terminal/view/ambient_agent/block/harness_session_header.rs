use warp_core::ui::appearance::Appearance;
use warp_terminal::model::BlockId;
use warpui::elements::{
    ConstrainedBox, CrossAxisAlignment, Flex, Hoverable, MainAxisSize, ParentElement, Shrinkable,
    Text,
};
use warpui::platform::Cursor;
use warpui::prelude::{Container, MouseStateHandle};
use warpui::text_layout::ClipConfig;
use warpui::{AppContext, Element, Entity, SingletonEntity, TypedActionView, View, ViewContext};

use crate::terminal::CLIAgent;
use crate::terminal::view::PADDING_LEFT;
use crate::ui_components::icons::Icon;

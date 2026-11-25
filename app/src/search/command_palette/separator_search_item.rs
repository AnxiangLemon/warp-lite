use ordered_float::OrderedFloat;
use warpui::elements::{Empty, Text};
use warpui::{AppContext, Element, SingletonEntity};

use crate::appearance::Appearance;
use crate::search::command_palette::mixer::CommandPaletteItemAction;
use crate::search::item::SearchItem;
use crate::search::result_renderer::ItemHighlightState;

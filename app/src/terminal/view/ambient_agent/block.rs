mod entry;
mod harness_session_header;
mod setup_command;
mod setup_command_text;

pub use entry::*;
pub use harness_session_header::*;
pub use setup_command::*;
pub use setup_command_text::*;
use warpui::prelude::Container;
use warpui::{AppContext, Element, ModelHandle};

use super::AmbientAgentViewModel;
use crate::ai::blocklist::block::view_impl::{
    CONTENT_ITEM_VERTICAL_MARGIN, WithContentItemSpacing,
};
use crate::terminal::view::PADDING_LEFT;

//! Inline menu for recalling shell commands with Up Arrow.
mod data_source;
mod search_item;
mod view;

pub use data_source::{AcceptHistoryItem, InlineHistoryMenuDataSource};
pub use view::{InlineHistoryMenuEvent, InlineHistoryMenuView};

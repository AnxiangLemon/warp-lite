use warp_completer::completer::SuggestionTypeName;
use warpui::App;
use warpui::text_layout::TextStyle;

use crate::appearance::Appearance;
use crate::terminal::input::decorations::InputBackgroundJobOptions;
use crate::terminal::input::tests::{
    add_window_with_bootstrapped_terminal, simulate_directory_for_completion,
};
use crate::terminal::model::session::SessionInfo;
use crate::themes::theme::AnsiColorIdentifier;

use std::sync::Arc;

use warpui::elements::MouseStateHandle;
use warpui::fonts::Weight;
use warpui::{Element, EntityId};

use super::{
    InlineBannerButtonState, InlineBannerCloseButton, InlineBannerContent, InlineBannerStyle,
    InlineBannerTextButton, InlineBannerTextButtonFont, InlineBannerTextButtonVariant,
    render_inline_block_list_banner,
};
use crate::appearance::Appearance;
use crate::terminal::model::session::Session;
use crate::terminal::view::open_in_warp::OpenablePath;
use crate::terminal::view::{InlineBannerId, TerminalAction};
use crate::util::openable_file_type::OpenableFileType;

#[derive(Clone, Copy, Debug)]
pub enum OpenInWarpBannerAction {
    OpenFile,
    LearnMore,
    Close,
}

pub struct OpenInWarpBannerState {
    pub id: InlineBannerId,
    pub target: OpenablePath,
    pub session: Arc<Session>,
    open_button_mouse_state: MouseStateHandle,
    learn_more_button_mouse_state: MouseStateHandle,
    close_button_mouse_state: MouseStateHandle,
}

impl OpenInWarpBannerState {
    pub fn new(id: InlineBannerId, openable_path: OpenablePath, session: Arc<Session>) -> Self {
        Self {
            id,
            target: openable_path,
            session,
            open_button_mouse_state: Default::default(),
            learn_more_button_mouse_state: Default::default(),
            close_button_mouse_state: Default::default(),
        }
    }
}

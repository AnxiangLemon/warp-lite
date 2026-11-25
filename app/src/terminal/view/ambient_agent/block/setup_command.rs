use std::sync::Arc;

use parking_lot::FairMutex;
use warp_core::ui::appearance::Appearance;
use warp_terminal::model::BlockId;
use warpui::prelude::{Container, Empty, MouseStateHandle};
use warpui::scene::{CornerRadius, Radius};
use warpui::{
    AppContext, Element, Entity, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext,
};

use crate::ai::agent::icons::{failed_icon, yellow_running_icon};
use crate::ai::blocklist::inline_action::inline_action_header::{
    ExpandedConfig, HeaderConfig, InteractionMode,
};
use crate::ai::blocklist::inline_action::inline_action_icons::green_check_icon;
use crate::ai::blocklist::inline_action::requested_command::VIEWING_COMMAND_DETAIL_MESSAGE;
use crate::terminal::TerminalModel;
use crate::terminal::event::BlockCompletedEvent;
use crate::terminal::model_events::{ModelEvent, ModelEventDispatcher};
use crate::terminal::view::ambient_agent::{
    AmbientAgentViewModel, AmbientAgentViewModelEvent, SetupCommandGroupId,
};

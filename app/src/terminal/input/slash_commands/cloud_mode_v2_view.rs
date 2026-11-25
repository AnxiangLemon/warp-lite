use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use pathfinder_geometry::vector::vec2f;
use warp_core::ui::appearance::Appearance;
use warp_core::ui::theme::Fill;
use warpui::elements::{
    Border, ChildAnchor, Clipped, ClippedScrollStateHandle, ClippedScrollable, ConstrainedBox,
    Container, CornerRadius, CrossAxisAlignment, DispatchEventResult, DropShadow, EventHandler,
    Flex, Hoverable, MainAxisSize, MouseInBehavior, MouseStateHandle, OffsetPositioning,
    ParentElement, PositionedElementAnchor, PositionedElementOffsetBounds, Radius, SavePosition,
    ScrollTarget, ScrollToPositionMode, ScrollbarWidth, Stack, Text,
};
use warpui::platform::Cursor;
use warpui::{
    AppContext, Element, Entity, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext,
};

use crate::search::data_source::QueryFilter;
use crate::search::item::SearchItemDetail;
use crate::search::mixer::{AddAsyncSourceOptions, SearchMixer, SearchMixerEvent};
use crate::search::result_renderer::{QueryResultRenderer, QueryResultRendererStyles};
use crate::search::slash_command_menu::static_commands::commands::COMMAND_REGISTRY;
use crate::terminal::input::buffer_model::{InputBufferModel, InputBufferUpdateEvent};
use crate::terminal::input::inline_menu::{QueryResultRendererExt as _, styles as inline_styles};
use crate::terminal::input::slash_command_model::{SlashCommandEntryState, SlashCommandModel};
use crate::terminal::input::slash_commands::{
    AcceptSlashCommandOrSavedPrompt, GuiSlashCommandDataSource, GuiZeroStateDataSource,
    UpdatedActiveCommands, saved_prompts_data_source,
};
use crate::terminal::input::suggestions_mode_model::{
    InputSuggestionsModeEvent, InputSuggestionsModeModel,
};

const MENU_WIDTH: f32 = 320.;

const MENU_VERTICAL_PADDING: f32 = 4.;

use ai::skills::{SkillProvider, SkillReference, SkillScope};
use fuzzy_match::FuzzyMatchResult;
use ordered_float::OrderedFloat;
use warp_core::ui::icons::Icon;
use warp_core::ui::theme::Fill;
use warp_util::local_or_remote_path::LocalOrRemotePath;
use warpui::elements::{
    ConstrainedBox, Container, CrossAxisAlignment, Flex, Highlight, ParentElement, Shrinkable, Text,
};
use warpui::fonts::{Properties, Weight};
use warpui::keymap::Keystroke;
use warpui::scene::{CornerRadius, Radius};
use warpui::text_layout::ClipConfig;
use warpui::{
    AppContext, Element, Entity, EntityId, ModelContext, ModelHandle, SingletonEntity as _,
};

use crate::appearance::Appearance;
use crate::search::data_source::{Query, QueryResult};
use crate::search::mixer::DataSourceRunErrorWrapper;
use crate::search::result_renderer::ItemHighlightState;
use crate::search::{SearchItem, SyncDataSource};
use crate::terminal::input::inline_menu::{
    InlineMenuAction, InlineMenuMessageArgs, InlineMenuType, default_navigation_message_items,
    styles as inline_styles,
};
use crate::terminal::input::message_bar::{Message, MessageItem};
use crate::terminal::input::skills::{SelectableSkill, query_selectable_skills};
use crate::terminal::model::session::active_session::{ActiveSession, ActiveSessionEvent};
use crate::terminal::view::ambient_agent::AmbientAgentViewModel;

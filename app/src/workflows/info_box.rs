use std::collections::HashMap;
use std::ops::Range;

use string_offset::CharOffset;
use warp_core::features::FeatureFlag;
use warp_core::settings::Setting;
use warp_errors::report_error;
use warpui::color::ColorU;
use warpui::elements::{
    self, Align, Border, Clipped, ClippedScrollStateHandle, ClippedScrollable, ConstrainedBox,
    Container, CornerRadius, CrossAxisAlignment, DropShadow, Flex, Highlight, Icon,
    MainAxisAlignment, MainAxisSize, MouseStateHandle, ParentElement, Radius, Rect, Shrinkable,
    Stack, Text,
};
use warpui::fonts::{Properties, Weight};
use warpui::geometry::vector::Vector2F;
use warpui::keymap::Keystroke;
use warpui::presenter::ChildView;
use warpui::text_layout::{ClipConfig, TextStyle};
use warpui::ui_components::button::ButtonVariant;
use warpui::ui_components::components::{UiComponent, UiComponentStyles};
use warpui::{
    AppContext, Element, Entity, EventContext, SingletonEntity, TypedActionView, View, ViewContext,
    ViewHandle,
};

use super::command_parser::{
    WorkflowArgumentIndex, WorkflowDisplayData, compute_workflow_display_data,
};
use super::workflow::Argument;
use super::workflow_view::env_var_selector::{EnvVarSelector, EnvVarSelectorEvent};
use super::{AIWorkflowOrigin, CloudWorkflow};
use crate::ai::blocklist::ai_brand_color;
use crate::appearance::Appearance;
use crate::cloud_object::CloudObjectMetadataExt;
use crate::cloud_object::model::actions::{ObjectActionType, ObjectActions};
use crate::server::ids::SyncId;
use crate::settings::InputModeSettings;
use crate::terminal::block_list_viewport::InputMode;
use crate::terminal::input::InputAction;
use crate::terminal::view::TerminalAction;
use crate::ui_components::buttons::icon_button;
use crate::ui_components::icons;
use crate::util::color::coloru_with_opacity;
use crate::view_components::FilterableDropdownOrientation;
use crate::workflows::WorkflowType;
use crate::workspace::WorkspaceAction;

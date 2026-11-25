//! Loading screen UI for cloud mode initialization.

use markdown_parser::{FormattedText, FormattedTextFragment, FormattedTextLine};
use warp_core::ui::Icon;
use warp_core::ui::appearance::Appearance;
use warp_core::ui::theme::AnsiColorIdentifier;
use warpui::elements::shimmering_text::ShimmeringTextStateHandle;
use warpui::elements::{
    Align, Border, ConstrainedBox, Container, CrossAxisAlignment, Element, Expanded, Flex,
    FormattedTextElement, MainAxisAlignment, MainAxisSize, ParentElement, SelectableArea,
    SelectionHandle, Text,
};
use warpui::fonts::{Properties, Weight};
use warpui::prelude::{CornerRadius, Radius};
use warpui::text_layout::TextAlignment;
use warpui::ui_components::components::UiComponent;
use warpui::{AppContext, Entity, ModelHandle, SingletonEntity, WeakViewHandle};

use crate::ai::agent_tips::{AITip, AITipModel};
use crate::ai::loading::shimmering_warp_loading_text;
use crate::ai::orchestration::CloudAgentStartupPresentation;
use crate::terminal::view::ambient_agent::CloudModeTip;
use crate::ui_components::blended_colors;
use crate::workspaces::user_workspaces::UserWorkspaces;

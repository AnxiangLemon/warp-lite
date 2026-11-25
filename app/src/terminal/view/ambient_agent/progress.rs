//! Progress steps UI component for displaying multi-step loading/setup flows.

use std::borrow::Cow;
use std::time::Duration;

use pathfinder_geometry::vector::vec2f;
use warp_core::ui::Icon;
use warp_core::ui::appearance::Appearance;
use warpui::elements::{
    Border, ChildAnchor, ConstrainedBox, Container, CornerRadius, CrossAxisAlignment, Flex,
    MainAxisAlignment, MainAxisSize, OffsetPositioning, ParentElement, PositionedElementAnchor,
    PositionedElementOffsetBounds, Radius, Rect, SavePosition, Stack, Text,
};
use warpui::{AppContext, Element, WindowId};

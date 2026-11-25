use std::marker::PhantomData;
use std::ops::Range;

use itertools::Itertools;
use warpui::elements::{
    ConstrainedBox, Container, Empty, Flex, ParentElement, SavePosition, ScrollStateHandle,
    Scrollable, ScrollableElement, ScrollbarWidth, Text, UniformList, UniformListState,
};
use warpui::ui_components::components::{UiComponent, UiComponentStyles};
use warpui::{
    Action, AppContext, Element, Entity, ModelHandle, SingletonEntity, View, ViewContext,
    ViewHandle, WeakViewHandle,
};

use crate::appearance::Appearance;
use crate::search::QueryFilter;
use crate::search::mixer::SearchMixer;
use crate::search::search_bar::{
    CreateQueryResultRendererFn, SearchBar, SearchBarEvent, SearchBarState, SearchResultOrdering,
};

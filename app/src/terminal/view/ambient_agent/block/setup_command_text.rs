use std::collections::HashMap;

use warp_core::ui::Icon;
use warp_core::ui::appearance::Appearance;
use warpui::elements::ParentElement;
use warpui::prelude::{
    ConstrainedBox, Container, CrossAxisAlignment, Cursor, Flex, Hoverable, MouseStateHandle, Text,
};
use warpui::{
    AppContext, Element, Entity, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext,
};

use crate::ai::blocklist::agent_view::AgentViewController;
use crate::ai::blocklist::inline_action::inline_action_icons;
use crate::ai::blocklist::{BlocklistAIHistoryEvent, BlocklistAIHistoryModel};
use crate::terminal::view::ambient_agent::{AmbientAgentViewModel, AmbientAgentViewModelEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetupCommandGroupId(u64);

impl SetupCommandGroupId {
    fn initial() -> Self {
        Self(0)
    }
}

#[derive(Debug, Clone)]
pub struct SetupCommandState {
    did_execute_a_setup_command: bool,
    current_group_id: SetupCommandGroupId,
    next_group_id: u64,
    expanded_groups: HashMap<SetupCommandGroupId, bool>,
    running_group_id: Option<SetupCommandGroupId>,
}

impl Default for SetupCommandState {
    fn default() -> Self {
        let current_group_id = SetupCommandGroupId::initial();
        let mut expanded_groups = HashMap::new();
        expanded_groups.insert(current_group_id, true);
        Self {
            did_execute_a_setup_command: false,
            current_group_id,
            next_group_id: 1,
            expanded_groups,
            running_group_id: Some(current_group_id),
        }
    }
}

impl SetupCommandState {
    pub fn current_group_id(&self) -> SetupCommandGroupId {
        self.current_group_id
    }
    pub fn did_execute_a_setup_command(&self) -> bool {
        self.did_execute_a_setup_command
    }

    pub fn set_did_execute_a_setup_command(&mut self, value: bool) {
        self.did_execute_a_setup_command = value;
    }

    pub fn should_expand(&self, group_id: SetupCommandGroupId) -> bool {
        self.expanded_groups.get(&group_id).copied().unwrap_or(true)
    }

    pub fn set_should_expand(&mut self, group_id: SetupCommandGroupId, value: bool) {
        self.expanded_groups.insert(group_id, value);
    }

    pub fn is_running(&self, group_id: SetupCommandGroupId) -> bool {
        self.running_group_id == Some(group_id)
    }

    pub fn should_suppress_input_sync_for_current_group(&self) -> bool {
        self.current_group_id != SetupCommandGroupId::initial()
            && self.is_running(self.current_group_id)
    }

    pub fn start_new_group(&mut self) -> SetupCommandGroupId {
        let group_id = SetupCommandGroupId(self.next_group_id);
        self.next_group_id += 1;
        self.current_group_id = group_id;
        self.did_execute_a_setup_command = false;
        self.expanded_groups.insert(group_id, true);
        self.running_group_id = Some(group_id);
        group_id
    }

    pub fn finish_group(&mut self, group_id: SetupCommandGroupId) {
        if self.running_group_id == Some(group_id) {
            self.running_group_id = None;
        }
    }
}

#[cfg(test)]
#[path = "setup_command_text_tests.rs"]
mod tests;

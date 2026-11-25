use pathfinder_color::ColorU;
use pathfinder_geometry::vector::Vector2F;
use warp_core::ui::appearance::Appearance;
use warp_core::ui::theme::Fill;
use warpui::elements::{
    ConstrainedBox, Container, CornerRadius, CrossAxisAlignment, Empty, Expanded, Flex, Hoverable,
    MainAxisSize, MouseStateHandle, ParentElement, Radius, Shrinkable, Text,
};
use warpui::fonts::Properties;
use warpui::fonts::Weight::Bold;
use warpui::platform::Cursor;
use warpui::text_layout::ClipConfig;
use warpui::{AppContext, Element, EntityId, EventContext, SingletonEntity};

use crate::ai::agent::conversation::{AIConversation, AIConversationId};
use crate::ai::agent_conversations_model::entry::AgentConversationEntryId;
use crate::ai::agent_conversations_model::{
    AgentConversationNavigationSubject, AgentConversationsModel,
};
use crate::ai::blocklist::BlocklistAIHistoryModel;
use crate::terminal::view::TerminalAction;
use crate::ui_components::blended_colors;
use crate::ui_components::icons::Icon;
use crate::workspace::{RestoreConversationLayout, WorkspaceAction, WorkspaceRegistry};

/// True if the conversation is open in some other visible pane. Hidden
/// child-agent panes are excluded so unopened children don't look
/// "already open".
pub(crate) fn is_conversation_open_in_other_visible_view(
    conversation_id: AIConversationId,
    self_terminal_view_id: EntityId,
    app: &AppContext,
) -> bool {
    let Some(owner) =
        BlocklistAIHistoryModel::as_ref(app).terminal_surface_id_for_conversation(&conversation_id)
    else {
        return false;
    };
    if owner == self_terminal_view_id {
        return false;
    }
    pane_group_id_containing_terminal_view(owner, app).is_some()
}

/// Finds the pane group containing the given terminal view across all
/// visible panes/tabs. Used to distinguish same-tab vs cross-tab focus.
pub(crate) fn pane_group_id_containing_terminal_view(
    terminal_view_id: EntityId,
    app: &AppContext,
) -> Option<EntityId> {
    let registry = WorkspaceRegistry::as_ref(app);
    for (_, workspace_handle) in registry.all_workspaces(app) {
        let workspace = workspace_handle.as_ref(app);
        for pane_group_handle in workspace.tab_views() {
            let pane_group = pane_group_handle.as_ref(app);
            for pane_id in pane_group.visible_pane_ids() {
                if let Some(terminal_view) = pane_group.terminal_view_from_pane_id(pane_id, app)
                    && terminal_view.id() == terminal_view_id
                {
                    return Some(pane_group_handle.id());
                }
            }
        }
    }
    None
}

/// Navigates to a child agent's pane: focuses an existing sibling pane,
/// activates the owning tab, or splits off a new pane.
pub(crate) fn dispatch_focus_or_open_child_agent_pane(
    conversation_id: AIConversationId,
    self_terminal_view_id: EntityId,
    ctx: &mut EventContext,
    app: &AppContext,
) {
    if let Some(owner_view_id) =
        BlocklistAIHistoryModel::as_ref(app).terminal_surface_id_for_conversation(&conversation_id)
        && owner_view_id != self_terminal_view_id
        && let Some(owner_pane_group_id) =
            pane_group_id_containing_terminal_view(owner_view_id, app)
    {
        let self_pane_group_id = pane_group_id_containing_terminal_view(self_terminal_view_id, app);
        if Some(owner_pane_group_id) == self_pane_group_id {
            ctx.dispatch_typed_action(TerminalAction::RevealChildAgent { conversation_id });
        } else {
            ctx.dispatch_typed_action(WorkspaceAction::FocusTerminalViewInWorkspace {
                terminal_view_id: owner_view_id,
            });
        }
        return;
    }
    ctx.dispatch_typed_action(TerminalAction::OpenChildAgentInNewPane { conversation_id });
}

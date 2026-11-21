use warpui::UpdateView;

use super::{
    AIAgentExchangeId, AIConversationId, CONTEXT_MENU_WIDTH, ContextMenuAction, ContextMenuState,
    EntityId, MenuItem, RichContentLink, TerminalAction, TerminalModel, TerminalView, Tip, TipHint,
    ViewContext, mark_feature_used_and_write_to_user_defaults,
};

impl TerminalView {
    pub(super) fn ai_block_copying_menu_items(
        &self,
        ai_block_view_id: EntityId,
        ai_conversation_id: AIConversationId,
        hovered_link: Option<RichContentLink>,
        model: &TerminalModel,
        ctx: &mut ViewContext<Self>,
    ) -> Vec<MenuItem<TerminalAction>> {
        {
            let _ = (
                ai_block_view_id,
                ai_conversation_id,
                hovered_link,
                model,
                ctx,
            );
            Vec::new()
        }
    }

    pub(super) fn create_copy_debugging_menu_item(
        &self,
        ai_exchange_id: AIAgentExchangeId,
        ai_conversation_id: AIConversationId,
        ctx: &mut ViewContext<Self>,
    ) -> Vec<(String, ContextMenuAction)> {
        {
            let _ = (ai_exchange_id, ai_conversation_id, ctx);
            Vec::new()
        }
    }

    pub(super) fn show_context_menu(
        &mut self,
        menu_state: ContextMenuState,
        items: Vec<MenuItem<TerminalAction>>,
        ctx: &mut ViewContext<Self>,
    ) {
        ctx.update_view(&self.context_menu, |context_menu, view_ctx| {
            context_menu.set_origin(menu_state.menu_type.origin());
            context_menu.set_width(CONTEXT_MENU_WIDTH);
            // This will also reset the selection.
            context_menu.set_items(items, view_ctx);
        });

        self.context_menu_state = Some(menu_state);
        ctx.focus(&self.context_menu);
        ctx.notify();

        self.tips_completed.update(ctx, |tips, ctx| {
            mark_feature_used_and_write_to_user_defaults(
                Tip::Hint(TipHint::BlockAction),
                tips,
                ctx,
            );
            ctx.notify();
        });
    }
}

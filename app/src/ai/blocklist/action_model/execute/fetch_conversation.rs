use ai::agent::action_result::FetchConversationResult;
use futures::FutureExt;
use futures::future::BoxFuture;
use warpui::{Entity, ModelContext};

use super::{ActionExecution, AnyActionExecution, ExecuteActionInput, PreprocessActionInput};
use crate::ai::agent::AIAgentActionResultType;

pub struct FetchConversationExecutor;

impl FetchConversationExecutor {
    pub fn new() -> Self {
        Self
    }

    pub(super) fn should_autoexecute(
        &self,
        _input: ExecuteActionInput,
        _ctx: &mut ModelContext<Self>,
    ) -> bool {
        false
    }

    pub(super) fn execute(
        &mut self,
        input: ExecuteActionInput,
        ctx: &mut ModelContext<Self>,
    ) -> AnyActionExecution {
        let _ = (input, ctx);
        ActionExecution::<()>::Sync(AIAgentActionResultType::FetchConversation(
            FetchConversationResult::Error(
                "Agent conversations are unavailable in this build".to_owned(),
            ),
        ))
        .into()
    }

    pub(super) fn preprocess_action(
        &mut self,
        _input: PreprocessActionInput,
        _ctx: &mut ModelContext<Self>,
    ) -> BoxFuture<'static, ()> {
        futures::future::ready(()).boxed()
    }
}

impl Entity for FetchConversationExecutor {
    type Event = ();
}

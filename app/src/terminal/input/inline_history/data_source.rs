//! Shell command history for the inline Up Arrow menu.

use chrono::Local;
use ordered_float::OrderedFloat;
use warpui::{AppContext, Entity, ModelHandle, SingletonEntity};

use super::search_item::InlineHistoryItem;
use crate::search::SyncDataSource;
use crate::search::data_source::{Query, QueryFilter, QueryResult};
use crate::search::mixer::DataSourceRunErrorWrapper;
use crate::terminal::history::History;
use crate::terminal::input::inline_menu::{
    InlineMenuAction, InlineMenuClickBehavior, InlineMenuType,
};
use crate::terminal::model::session::active_session::ActiveSession;

#[derive(Clone, Debug)]
pub struct AcceptHistoryItem {
    pub command: String,
}

impl InlineMenuAction for AcceptHistoryItem {
    const MENU_TYPE: InlineMenuType = InlineMenuType::InlineHistoryMenu;

    fn click_behavior(&self) -> InlineMenuClickBehavior {
        InlineMenuClickBehavior::SelectOnClick
    }
}

pub struct InlineHistoryMenuDataSource {
    active_session: ModelHandle<ActiveSession>,
}

impl InlineHistoryMenuDataSource {
    pub fn new(active_session: ModelHandle<ActiveSession>) -> Self {
        Self { active_session }
    }
}

impl SyncDataSource for InlineHistoryMenuDataSource {
    type Action = AcceptHistoryItem;

    fn run_query(
        &self,
        query: &Query,
        ctx: &AppContext,
    ) -> Result<Vec<QueryResult<Self::Action>>, DataSourceRunErrorWrapper> {
        if !query.filters.is_empty() && !query.filters.contains(&QueryFilter::Commands) {
            return Ok(Vec::new());
        }

        let prefix = query.text.trim();
        let session_id = self
            .active_session
            .as_ref(ctx)
            .session(ctx)
            .map(|session| session.id());
        let results = History::as_ref(ctx)
            .up_arrow_commands(session_id, ctx)
            .into_iter()
            .filter(|suggestion| suggestion.normalized_text().starts_with(prefix))
            .enumerate()
            .map(|(index, suggestion)| {
                let entry = suggestion.entry;
                QueryResult::from(InlineHistoryItem::new(
                    suggestion.normalized_text().to_owned(),
                    entry.start_ts.unwrap_or_else(Local::now),
                    prefix.len(),
                    OrderedFloat(index as f64),
                ))
            })
            .collect();
        Ok(results)
    }
}

impl Entity for InlineHistoryMenuDataSource {
    type Event = ();
}

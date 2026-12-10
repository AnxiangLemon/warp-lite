use crate::search::mixer::SearchMixer;

pub type CommandSearchMixer = SearchMixer<CommandSearchItemAction>;

#[derive(Clone, Debug)]
pub struct AcceptedHistoryItem {
    pub command: String,
}

#[derive(Clone, Debug)]
pub enum CommandSearchItemAction {
    AcceptHistory(AcceptedHistoryItem),
    ExecuteHistory(String),
}

#[cfg(test)]
#[path = "searcher_tests.rs"]
mod tests;

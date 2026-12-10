//! Exports helper test-only methods for use in unit and integration tests.
use itertools::Itertools;

use super::block_list::BlockGridMatch;
use super::{BlockListFindRun, TerminalFindModel};
use crate::terminal::model::terminal_model::BlockIndex;

impl TerminalFindModel {
    pub fn visible_block_list_match_count(&self) -> usize {
        // On the async path, `match_count` already excludes filter-hidden
        // matches, so it reports the visible count consistent with the sync
        // branch below.
        if let Some(controller) = self.async_find_controller.as_ref() {
            return controller.match_count();
        }
        self.block_list_find_run
            .as_ref()
            .map(|run| {
                run.matches()
                    .filter(|find_match| !find_match.is_filtered)
                    .collect_vec()
                    .len()
            })
            .unwrap_or(0)
    }
}

impl BlockListFindRun {
    pub fn matches_for_block(&self, index: BlockIndex) -> impl Iterator<Item = &BlockGridMatch> {
        self.matches()
            .filter(move |find_match| find_match.matches_block(index))
    }

    pub fn focused_match_block_index(&self) -> Option<BlockIndex> {
        let index = self.focused_match_index()?;
        self.matches().nth(index).map(|matched| matched.block_index)
    }
}

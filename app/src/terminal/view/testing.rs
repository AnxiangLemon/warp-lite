//! Module for test-only convenience methods on `TerminalView`.
use warpui::ModelHandle;

use super::TerminalView;
use crate::terminal::find::TerminalFindModel;

impl TerminalView {
    pub fn find_model(&self) -> &ModelHandle<TerminalFindModel> {
        &self.find_model
    }

    #[cfg(test)]
    pub fn rich_content_view_count_for_test(&self) -> usize {
        self.rich_content_views.len()
    }
}

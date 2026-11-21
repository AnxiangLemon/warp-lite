use std::collections::HashMap;
use std::sync::Arc;

use futures_util::stream::AbortHandle;
use warpui::{Entity, SingletonEntity, WeakViewHandle, WindowId};

use super::notebook::NotebookView;
use crate::cloud_object::Owner;
use crate::server::ids::SyncId;
use crate::workspace::PaneViewLocator;

/// A singleton model tracking open notebooks.
///
/// This is tightly tied to the [workspace](crate::workspace::Workspace) and
/// [pane group](crate::pane_group::PaneGroup) views, as they contain all open notebook panes.
///
/// The overall flow is:
/// 1. A `Workspace` is asked to open a notebook (from the Warp Drive index, universal search, etc.).
/// 2. It checks the `NotebookManager` to see if the notebook is already open.
/// 3. If it is, the existing notebook pane is focused (this may be in another window).
/// 4. If not, the `Workspace` uses the `NotebookManager` to create a new notebook pane and
///    attaches it to the active tab.
/// 5. When the new pane is attached to a pane group, it registers itself with the `NotebookManager`.
///    This is because we need the pane group's ID in order to re-focus the pane.
/// 6. When the pane is closed, it de-registers itself from the `NotebookManager`.
///
/// During session restoration, notebook panes are created and attached by the `PaneGroup`.
///
/// NotebookManager also manages a cache of the raw, unformatted text of notebooks
/// which is needed for notebook search.
pub struct NotebookManager {
    panes_by_hashed_id: HashMap<String, NotebookPaneData>,
    // Cache
    raw_text_by_hashed_id: HashMap<String, NotebookRawTextStatus>,
}

#[derive(Debug)]
pub enum NotebookRawTextStatus {
    NotParsed,
    ParseInFlight(AbortHandle),
    // We store this as an arc so it can be used in fuzzy searches
    // without cloning the notebook's entire parsed contents.
    Parsed(Arc<str>),
    ParseError,
}

/// Source for a new notebook pane.
#[derive(Debug, Clone)]
pub enum NotebookSource {
    Existing(SyncId),
    New {
        title: Option<String>,
        owner: Owner,
        initial_folder_id: Option<SyncId>,
    },
}

impl NotebookManager {
    /// If the notebook is already open in a pane, finds the location of that pane.
    pub fn find_pane(&self, source: &NotebookSource) -> Option<(WindowId, PaneViewLocator)> {
        match source {
            NotebookSource::Existing(notebook_id) => {
                let pane_data = self.panes_by_hashed_id.get(&notebook_id.uid())?;
                Some((pane_data.window_id, pane_data.locator))
            }
            NotebookSource::New { .. } => None,
        }
    }

    /// Returns the raw text of a given notebook id - if it exists in the cache.
    pub fn notebook_raw_text(&self, notebook_id: SyncId) -> Option<&str> {
        match self
            .raw_text_by_hashed_id
            .get(&notebook_id.uid())
            .unwrap_or(&NotebookRawTextStatus::NotParsed)
        {
            NotebookRawTextStatus::Parsed(text) => Some(text),
            _ => None,
        }
    }

    /// Swap the ID of the notebook open in a pane. This assumes the pane location and view are
    /// unchanged.
    pub(super) fn swap_notebook(&mut self, old_id: SyncId, new_id: SyncId) {
        if let Some(mut pane_data) = self.panes_by_hashed_id.remove(&old_id.uid()) {
            debug_assert_eq!(pane_data.notebook_id, old_id);
            pane_data.notebook_id = new_id;
            debug_assert!(
                self.panes_by_hashed_id
                    .insert(new_id.uid(), pane_data)
                    .is_none(),
                "New notebook was already open"
            );
        } else {
            log::warn!("Tried to swap notebooks, but the old one was not open");
        }
    }
}

struct NotebookPaneData {
    notebook_id: SyncId,
    window_id: WindowId,
    handle: WeakViewHandle<NotebookView>,
    locator: PaneViewLocator,
}

impl Entity for NotebookManager {
    type Event = ();
}

impl SingletonEntity for NotebookManager {}

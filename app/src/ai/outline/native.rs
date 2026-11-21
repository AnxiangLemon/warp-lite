use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use futures::stream::AbortHandle;
use repo_metadata::Repository;
use repo_metadata::repository::SubscriberId;
use warpui::{Entity, ModelHandle, SingletonEntity};

use super::OutlineStatus;

/// State for a repository outline, containing both the repository handle and the outline status.
#[derive(Debug)]
struct OutlineState {
    /// Handle to the repository model.
    repository: ModelHandle<Repository>,
    /// Current status of the outline.
    status: OutlineStatus,
    /// Subscriber ID for repository updates (if watching).
    subscriber_id: Option<SubscriberId>,
}

pub enum RepoOutlinesEvent {
    OutlinesUpdated(PathBuf),
}

pub struct RepoOutlines {
    outlines: HashMap<PathBuf, OutlineState>,

    /// Queue of paths to be scanned for git repo outlines.
    outline_queue: VecDeque<PathBuf>,

    /// An `AbortHandle` for the active outline computation task.
    active_outline_task: Option<AbortHandle>,

    indexing_enabled: bool,
}

impl RepoOutlines {
    /// Returns the `OutlineStatus` for the given path, if any.
    pub fn get_outline(&self, path: &Path) -> Option<(&OutlineStatus, PathBuf)> {
        let Ok(canonicalized_path) = dunce::canonicalize(path) else {
            return None;
        };
        self.get_outline_internal(&canonicalized_path)
    }

    /// Returns the `OutlineStatus` for the given path, if any. The input path has to be canonicalized.
    fn get_outline_internal(&self, path: &Path) -> Option<(&OutlineStatus, PathBuf)> {
        let mut path = path.to_owned();

        loop {
            if let Some(outline_state) = self.outlines.get(&path) {
                return Some((&outline_state.status, path));
            }

            if !path.pop() {
                break;
            }
        }
        None
    }

    pub fn is_directory_indexed(&self, directory: &Path) -> bool {
        self.get_outline(directory)
            .is_some_and(|(status, _)| matches!(status, OutlineStatus::Complete(_)))
    }
}

impl Entity for RepoOutlines {
    type Event = RepoOutlinesEvent;
}

impl SingletonEntity for RepoOutlines {}

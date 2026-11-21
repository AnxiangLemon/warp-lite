//! Module containing the definition of [`OpenedFilesModel`],
//! which tracks files that have been opened, organized by repository.

use std::collections::HashMap;

use instant::Instant;
use warp_util::local_or_remote_path::LocalOrRemotePath;
use warpui::{Entity, SingletonEntity};

/// Tracks opened files within a single repository.
/// Keys are repo-relative file paths (e.g. `src/main.rs`).
#[derive(Default, Clone)]
pub struct OpenedFilesInRepo(HashMap<String, Instant>);

impl OpenedFilesInRepo {
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Instant)> {
        self.0.iter()
    }
}

/// Model that tracks files that have been opened, organized by repository.
/// Maps repository root locations (local or remote) to their opened files.
#[derive(Default)]
pub struct OpenedFilesModel {
    opened_files: HashMap<LocalOrRemotePath, OpenedFilesInRepo>,
}

impl Entity for OpenedFilesModel {
    type Event = ();
}

impl SingletonEntity for OpenedFilesModel {}

impl OpenedFilesModel {
    /// Get all opened files for a specific repository.
    pub fn opened_files_for_repo(
        &self,
        repo_root: &LocalOrRemotePath,
    ) -> Option<&OpenedFilesInRepo> {
        self.opened_files.get(repo_root)
    }
}

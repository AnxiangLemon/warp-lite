use std::collections::HashSet;

use repo_metadata::RepoMetadataModel;
use repo_metadata::repositories::DetectedRepositories;
use warpui::App;

use super::*;
use crate::code::opened_files::OpenedFilesModel;
use crate::search::data_source::Query;
use crate::search::files::model::FileSearchModel;
use crate::search::files::search_item::FileSearchResult;

fn file(path: &str) -> FileSearchResult {
    FileSearchResult {
        path: path.to_string(),
        project_directory: "/project".to_string(),
        is_directory: false,
    }
}

fn dir(path: &str) -> FileSearchResult {
    FileSearchResult {
        path: path.to_string(),
        project_directory: "/project".to_string(),
        is_directory: true,
    }
}

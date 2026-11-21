use std::path::Path;

use warp_completer::completer::TopLevelCommandCaseSensitivity;
use warp_util::path::EscapeChar;

use super::OpenablePath;
use crate::util::openable_file_type::OpenableFileType;

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");

/// The root of the Cargo workspace.
fn workspace_root() -> &'static Path {
    Path::new(MANIFEST_DIR)
        .parent()
        .expect("Tests run from the app crate root")
}

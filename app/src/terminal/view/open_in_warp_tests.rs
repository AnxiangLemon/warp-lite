use std::path::Path;

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");

/// The root of the Cargo workspace.
fn workspace_root() -> &'static Path {
    Path::new(MANIFEST_DIR)
        .parent()
        .expect("Tests run from the app crate root")
}

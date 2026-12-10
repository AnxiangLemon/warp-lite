use std::collections::{HashMap, VecDeque};
use std::convert::TryInto;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once, OnceLock};
use std::{fs, thread};

use anyhow::{Context, Result, anyhow, bail};
use diesel::connection::{DefaultLoadingMode, SimpleConnection};
use diesel::result::Error;
use diesel::sqlite::SqliteConnection;
use diesel::{
    BelongingToDsl, BoolExpressionMethods, Connection, ExpressionMethods, GroupedBy,
    OptionalExtension, QueryDsl, RunQueryDsl, SelectableHelper,
};
use itertools::Itertools;
use libsqlite3_sys as sqlite3;
use num_traits::FromPrimitive;
use pathfinder_geometry::rect::RectF;
use pathfinder_geometry::vector::Vector2F;
use warp_errors::report_error;
use warpui::platform::FullscreenState;
use warpui::windowing::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH};

use super::block_list::{delete_blocks, save_block};
use super::model::{
    self, NewApp, NewCommand, NewTab, NewTabGroup, NewWindow, Project, SETTINGS_PANE_KIND,
    TERMINAL_PANE_KIND, Tab, TabGroup, Window,
};
use super::{
    BlockCompleted, FinishedCommandMetadata, ModelEvent, PersistedData, StartedCommandMetadata,
    WriterHandles, schema,
};
use crate::app_state::{
    AppState, BranchSnapshot, LeafContents, LeafSnapshot, PaneFlex, PaneNodeSnapshot,
    SettingsPaneSnapshot, SplitDirection, TabGroupSnapshot, TabSnapshot, TerminalPaneSnapshot,
    WindowSnapshot,
};
use crate::persistence::block_list::get_all_restored_blocks;
use crate::safe_info;
use crate::settings_view::SettingsSection;
use crate::suggestions::ignored_suggestions_model::SuggestionType;
use crate::tab::SelectedTabColor;
use crate::terminal::ShellLaunchData;
use crate::terminal::history::PersistedCommand;
use crate::themes::theme::AnsiColorIdentifier;
use crate::workspace::tab_group::TabGroupId;

// Choose a power of 2 that seems to be a reasonable upper bound for how many
// events to queue.
const CHANNEL_SIZE: usize = 1024;
const COMMANDS_COUNT_LIMIT: i64 = 10000;

const TERMINAL_DATABASE_FILE_NAME: &str = "terminal.sqlite3";

static INITIALIZED_DATABASE_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Opens the terminal database, reads saved state and starts the writer thread.
pub fn initialize() -> (Option<PersistedData>, Option<WriterHandles>) {
    unsafe {
        // Set up logging before any SQLite calls.
        init_logging();
    }
    let database_path = database_file_path();
    match init_db_at_path(&database_path) {
        Ok(mut conn) => {
            let _ = INITIALIZED_DATABASE_PATH.set(database_path.clone());
            let persisted_data = read_persisted_data(&mut conn);

            let writer_handles = match start_writer(conn, database_path.clone()) {
                Ok(writer_handles) => Some(writer_handles),
                Err(err) => {
                    report_db_error("starting writer", err, &database_path);
                    None
                }
            };

            (persisted_data, writer_handles)
        }
        Err(err) => {
            report_db_error("initialization", err, &database_path);
            (None, None)
        }
    }
}

/// Set when part of the saved session could not be restored at startup.
///
/// Snapshots replace the whole saved session, so writing one would permanently erase whatever
/// failed to load. While this is set, snapshots are skipped and the session on disk stays as it was
/// until the user removes it.
static SESSION_RESTORE_INCOMPLETE: AtomicBool = AtomicBool::new(false);

fn mark_session_restore_incomplete() {
    if !SESSION_RESTORE_INCOMPLETE.swap(true, Ordering::Relaxed) {
        log::warn!("Saved session was not fully restored; it will not be overwritten this run");
    }
}

fn read_persisted_data(conn: &mut SqliteConnection) -> Option<PersistedData> {
    match read_sqlite_data(conn) {
        Ok(app_state) => Some(app_state),
        Err(err) => {
            report_error!(anyhow::Error::new(err).context("Failed to read persisted data"));
            mark_session_restore_incomplete();
            None
        }
    }
}

/// Returns a read-only connection to the sqlite database.
/// We want only one write connection to exist and use event processing to write any data needed.
pub fn establish_ro_connection(database_url: &str) -> Result<SqliteConnection> {
    establish_connection(database_url, true)
}

fn establish_connection(database_url: &str, read_only: bool) -> Result<SqliteConnection> {
    let full_database_url = if read_only {
        &format!("file:{database_url}?mode=ro")
    } else {
        database_url
    };
    let mut conn = SqliteConnection::establish(full_database_url)?;
    conn.batch_execute(
        r#"
        PRAGMA foreign_keys = ON;           -- enforce foreign key constraints
        PRAGMA busy_timeout = 1000;         -- sleep for up to 1s if the database is busy
    "#,
    )?;

    // Enable WAL mode, checkpointing whenever the log is at least 500 pages long (in theory,
    // around 2MB). In addition, SQLite will automatically checkpoint when the app closes its
    // database connection.
    // The auto-checkpoint interval is lowered from the default of 1000 because all writes
    // already run in a background thread and can afford to checkpoint slightly more often.
    // At the default value, the WAL can grow larger than a typical database (for our usage).
    conn.batch_execute(
        r#"
        PRAGMA journal_mode=WAL;
        PRAGMA wal_autocheckpoint=500;
    "#,
    )
    .context("Failed to enable WAL")?;

    Ok(conn)
}

/// Set up SQLite [error logging](https://www.sqlite.org/errlog.html)
///
/// ## Safety
/// Setting up SQLite logging is not thread-safe. No other SQLite calls may be made while this
/// function is running.
unsafe fn init_logging() {
    unsafe {
        use std::ffi::{CStr, c_char, c_int, c_void};
        use std::{panic, ptr};

        extern "C-unwind" fn log_callback(_data: *mut c_void, err_code: c_int, msg: *const c_char) {
            // `err_code` is an extended error code (https://www.sqlite.org/rescode.html#primary_result_codes_versus_extended_result_codes).
            // In general, the least-significant byte of an extended error code is the primary error
            // code it belongs to. Each primary error code can also be used where an extended error
            // code is expected (for example, `SQLITE_SCHEMA` has no extended error codes).
            let primary_error_code = err_code & 0xFF;
            let level = match (primary_error_code, err_code) {
                // This usually means that a schema change invalidated a prepared statement.
                (sqlite3::SQLITE_SCHEMA, _) => log::Level::Debug,
                // These are used with sqlite3_log, in extensions.
                (sqlite3::SQLITE_NOTICE | sqlite3::SQLITE_WARNING, _) => log::Level::Warn,
                // According to the docs, this error means that the database file was moved (or deleted),
                // so SQLite can't safely modify it and the rollback journal:
                //     https://www.sqlite.org/rescode.html#readonly_dbmoved
                // This is mostly outside of Warp's control (e.g. the user or some system program is
                // moving around files in the user data directory), so downgrade to a warning.
                (_, sqlite3::SQLITE_READONLY_DBMOVED) => log::Level::Warn,
                _ => log::Level::Error,
            };

            // Safety: the message pointer came from the SQLite library, which promises that it's a
            // valid C string pointer.
            let msg = unsafe { CStr::from_ptr(msg) };
            let err_message = String::from_utf8_lossy(msg.to_bytes());
            // Sentry shouldn't panic, but to be safe, make sure we don't unwind across the FFI
            // boundary.
            let _ = panic::catch_unwind(|| {
                // We report SQLite errors to Sentry in a more-structured format so that they have
                // better grouping (all are under the same Sentry issue, with details for the specific
                // error kind). Warning and debug SQLite messages are logged - with the default
                // sentry_log configuration, warnings are added as breadcrumbs to other events and
                // debug messages are ignored.
                // In local builds without crash reporting, all SQLite messages get logged locally.

                log::log!(
                    level,
                    "SQLite error {} ({}): {}",
                    err_code,
                    sqlite3::code_to_str(err_code),
                    err_message
                );
            });
        }

        static INIT: Once = Once::new();
        INIT.call_once(|| {
            let null: *const c_void = ptr::null();
            // Diesel doesn't expose SQLite's logging/tracing APIs, but the FFI bindings do.
            let status = sqlite3::sqlite3_config(
                sqlite3::SQLITE_CONFIG_LOG,
                log_callback as extern "C-unwind" fn(_, _, _),
                null,
            );

            if status != sqlite3::SQLITE_OK {
                report_error!(
                    "Error setting up SQLite logging",
                    extra: { "status" => %sqlite3::code_to_str(status) }
                );
            }
        });
    }
}

/// Opens the initialized terminal database.
#[cfg(feature = "integration_tests")]
pub(super) fn init_db() -> Result<SqliteConnection> {
    init_db_at_path(&database_file_path())
}

fn init_db_at_path(db_path: &Path) -> Result<SqliteConnection> {
    anyhow::ensure!(
        db_path.is_absolute(),
        "SQLite database path must be absolute: {}",
        db_path.display()
    );
    // First, make sure the parent directory of the file exists, otherwise
    // we'll get an error if the file doesn't already exist.
    // If we fail to create the necessary directories, log a warning and
    // continue; we'll return a sqlite error if it actually fails to initialize
    // a database connection.
    let db_parent = db_path
        .parent()
        .expect("database file path should be absolute");
    if let Err(err) = std::fs::create_dir_all(db_parent) {
        log::warn!(
            "Encountered an error while creating parent directories for sqlite database: {err:#}"
        );
    }
    setup_database(db_path)
}

fn setup_database(database_path: &Path) -> Result<SqliteConnection> {
    let db_url = database_path
        .to_str()
        .ok_or_else(|| anyhow!("Failed to convert db path to a string"))?;
    let mut conn = establish_connection(db_url, false)?;

    safe_info!(
        safe: ("Connecting to SQLite database"),
        full: ("Connecting to SQLite database at {db_url}")
    );
    persistence::initialize_schema(&mut conn).context("Failed to initialize terminal schema")?;
    Ok(conn)
}

/// Returns the SQLite writer's startup path once known.
pub fn database_file_path() -> PathBuf {
    INITIALIZED_DATABASE_PATH.get().cloned().unwrap_or_else(|| {
        warp_core::paths::secure_state_dir()
            .unwrap_or_else(warp_core::paths::state_dir)
            .join(TERMINAL_DATABASE_FILE_NAME)
    })
}

fn start_writer(mut conn: SqliteConnection, database_path: PathBuf) -> Result<WriterHandles> {
    let (tx, rx) = std::sync::mpsc::sync_channel(CHANNEL_SIZE);
    let handle = thread::Builder::new()
        .name("SQLite Writer".into())
        .spawn(move || {
            loop {
                let events = match rx.recv() {
                    Ok(event) => {
                        // Wait for there to be at least one event, but collect any other pending
                        // events too. This way, we can start dropping redundant events if the
                        // writer thread is falling behind.
                        let mut events = vec![event];
                        events.extend(rx.try_iter());
                        deduplicate_events(events)
                    }
                    Err(_) => {
                        log::warn!(
                            "SQLite event sender has closed; terminating SQLite writer thread."
                        );
                        break;
                    }
                };

                for event in events {
                    match event {
                        ModelEvent::Terminate => {
                            log::info!("Shutting down SQLite writer thread");
                            return;
                        }
                        event => {
                            if let Err(err) = handle_model_event(event, &mut conn) {
                                report_db_error("Model", err, &database_path);
                            }
                        }
                    }
                }
            }
        })?;
    Ok(WriterHandles { handle, sender: tx })
}

/// Handles a single [`ModelEvent`] by dispatching to an event-specific function.
/// [`ModelEvent::Terminate`] is handled by the writer loop.
fn handle_model_event(event: ModelEvent, connection: &mut SqliteConnection) -> anyhow::Result<()> {
    match event {
        ModelEvent::Terminate => {
            panic!("Unhandled control-flow event {event:?}");
        }
        ModelEvent::SaveBlock(BlockCompleted {
            pane_id,
            block,
            is_local,
        }) => save_block(connection, pane_id, &block, is_local).context("error saving block"),
        ModelEvent::DeleteBlocks(pane_id) => {
            // Delete the blocks even if the setting is off so users can still remove
            // panes and have their data deleted locally.
            delete_blocks(connection, pane_id).context("error deleting blocks")
        }
        ModelEvent::Snapshot(app_state) => {
            if SESSION_RESTORE_INCOMPLETE.load(Ordering::Relaxed) {
                return Ok(());
            }
            save_app_state(connection, &app_state).context("error saving app state")
        }
        ModelEvent::UpsertProject { project } => {
            save_project(connection, project).context("error upserting project")
        }
        ModelEvent::DeleteProject { path } => {
            delete_project(connection, &path).context("error deleting project")
        }
        ModelEvent::InsertCommand { metadata } => {
            insert_command(connection, metadata).context("error inserting command")
        }
        ModelEvent::UpdateFinishedCommand { metadata } => {
            update_finished_command(connection, metadata).context("error updating finished command")
        }
        ModelEvent::AddIgnoredSuggestion {
            suggestion,
            suggestion_type,
        } => add_ignored_suggestion(connection, suggestion, suggestion_type)
            .context("error adding ignored suggestion"),
        ModelEvent::RemoveIgnoredSuggestion {
            suggestion,
            suggestion_type,
        } => remove_ignored_suggestion(connection, suggestion, suggestion_type)
            .context("error removing ignored suggestion"),
    }
}

/// Report a database error and additional context for debugging.
fn report_db_error(err_kind: &str, err: anyhow::Error, database_path: &Path) {
    // Sentry reports indicate that the database is sometimes missing/inaccessible, so check its
    // permissions and whether or not it exists.
    fn log_access(prefix: &str, path: &Path) {
        match fs::metadata(path) {
            Ok(metadata) => {
                cfg_if::cfg_if! {
                    if #[cfg(windows)] {
                        use async_fs::windows::MetadataExt;
                        // Windows does not have the same notion of permissions as Unix-based file systems.
                        // See more about what File Attributes contain [here](https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants).
                        let attributes = metadata.file_attributes();
                        safe_info!(
                            safe: ("{prefix} attributes: {attributes}"),
                            full: ("{prefix} {} attributes: {attributes}", path.display())
                        );
                    } else {
                        use async_fs::unix::PermissionsExt;
                        let mode = metadata.permissions().mode();
                        safe_info!(
                            safe: ("{prefix} permissions: {mode:o}"),
                            full: ("{prefix} {} permissions: {mode:o}", path.display())
                        );
                    }
                }
            }
            Err(err) => {
                safe_info!(
                    safe: ("{prefix} is inaccessible: {err}"),
                    full: ("{prefix} {} is inaccessible: {err}", path.display())
                );
            }
        }
    }

    if let Some(parent) = database_path.parent() {
        log_access("Database directory", parent);
    }
    log_access("Database", database_path);

    report_error!(err.context(format!("SQLite {err_kind} error")));
}

/// Filter a collection of model events to remove skippable events:
/// * [`ModelEvent::Snapshot`] includes the entire app state, so we only need the latest one.
fn deduplicate_events(events: Vec<ModelEvent>) -> Vec<ModelEvent> {
    let last_snapshot = events
        .iter()
        .enumerate()
        .rfind(|(_, event)| matches!(event, ModelEvent::Snapshot(_)));
    match last_snapshot {
        Some((last_snapshot_index, _)) => events
            .into_iter()
            .enumerate()
            .filter_map(|(index, event)| match event {
                ModelEvent::Snapshot(_) if index < last_snapshot_index => None,
                event => Some(event),
            })
            .collect(),
        None => events,
    }
}

// Used in the save_app_state function to help make the code more readable.
struct SaveAppStateNodeTraversal<'a> {
    node: &'a PaneNodeSnapshot,
    flex: Option<f32>,
    parent_pane_node_id: Option<i32>,
}

fn has_persisted_contents(node: &PaneNodeSnapshot) -> bool {
    match node {
        PaneNodeSnapshot::Branch(branch) => branch
            .children
            .iter()
            .any(|(_, child)| has_persisted_contents(child)),
        PaneNodeSnapshot::Leaf(_) => true,
    }
}

// Saves the app state snapshot in the sqlite database. Removes any old app state.
// Does so in a transaction so we're never in a partial state.
fn save_app_state(conn: &mut SqliteConnection, app_state: &AppState) -> Result<()> {
    conn.transaction::<(), Error, _>(|conn| {
        // Remove old app state
        diesel::delete(schema::app::dsl::app).execute(conn)?;
        diesel::delete(schema::terminal_panes::dsl::terminal_panes).execute(conn)?;
        diesel::delete(schema::settings_panes::dsl::settings_panes).execute(conn)?;
        diesel::delete(schema::pane_leaves::dsl::pane_leaves).execute(conn)?;
        diesel::delete(schema::pane_branches::dsl::pane_branches).execute(conn)?;
        diesel::delete(schema::pane_nodes::dsl::pane_nodes).execute(conn)?;
        diesel::delete(schema::tabs::dsl::tabs).execute(conn)?;
        diesel::delete(schema::tab_groups::dsl::tab_groups).execute(conn)?;
        diesel::delete(schema::windows::dsl::windows).execute(conn)?;

        let mut active_window_id = None;

        for (idx, window) in app_state.windows.iter().enumerate() {
            let mut active_tab_index = 0;
            let persisted_tabs: Vec<_> = window
                .tabs
                .iter()
                .enumerate()
                .filter_map(|(idx, tab)| {
                    if !has_persisted_contents(&tab.root) {
                        return None;
                    }
                    active_tab_index += usize::from(idx < window.active_tab_index);
                    Some(tab)
                })
                .collect();
            let active_tab_index: i32 = active_tab_index
                .min(persisted_tabs.len().saturating_sub(1))
                .try_into()
                .unwrap_or(0);

            // In the database each individual field is nullable but in practice these
            // fields are either all null or all non-null as they together represent
            // the stored window bound. Bounds smaller than the platform minimum
            // window size are treated as missing so that we fall back to default
            // geometry on restore instead of replaying a corrupt size (see GH#10083).
            let (window_width, window_height, origin_x, origin_y) = match window.bounds {
                Some(rect)
                    if rect.size().x() >= MIN_WINDOW_WIDTH
                        && rect.size().y() >= MIN_WINDOW_HEIGHT =>
                {
                    (
                        Some(rect.size().x()),
                        Some(rect.size().y()),
                        Some(rect.origin().x()),
                        Some(rect.origin().y()),
                    )
                }
                _ => (None, None, None, None),
            };

            let new_window = NewWindow {
                active_tab_index,
                window_width,
                window_height,
                origin_x,
                origin_y,
                quake_mode: window.quake_mode,
                universal_search_width: window.universal_search_width,

                vertical_tabs_panel_open: window.vertical_tabs_panel_open,
                fullscreen_state: window.fullscreen_state as i32,
            };
            diesel::insert_into(schema::windows::dsl::windows)
                .values(new_window)
                .execute(conn)?;

            // We cannot directly return the id from the insert so perform
            // a second query for the id https://github.com/diesel-rs/diesel/issues/771.
            let window_id: i32 = schema::windows::dsl::windows
                .select(schema::windows::columns::id)
                .order(schema::windows::columns::id.desc())
                .first(conn)?;

            if app_state
                .active_window_index
                .map(|id| id == idx)
                .unwrap_or(false)
            {
                active_window_id = Some(window_id)
            }

            // Insert tab groups first so we can map each `TabGroupId` to a
            // DB row id when inserting the tabs below.
            let mut tab_group_row_ids: HashMap<TabGroupId, i32> = HashMap::new();
            if !window.tab_groups.is_empty() {
                let new_tab_groups: Vec<NewTabGroup> = window
                    .tab_groups
                    .iter()
                    .map(|group| NewTabGroup {
                        window_id,
                        name: group.name.clone(),
                        color: match group.color {
                            SelectedTabColor::Unset => None,
                            _ => serde_yaml::to_string(&group.color).ok(),
                        },
                        collapsed: group.collapsed,
                        pinned: group.pinned,
                    })
                    .collect();
                diesel::insert_into(schema::tab_groups::dsl::tab_groups)
                    .values(new_tab_groups)
                    .execute(conn)?;

                // SQLite assigns ids in insertion order, so the inserted rows
                // share the order of `window.tab_groups`.
                let inserted_ids: Vec<i32> = schema::tab_groups::dsl::tab_groups
                    .filter(schema::tab_groups::columns::window_id.eq(window_id))
                    .select(schema::tab_groups::columns::id)
                    .order(schema::tab_groups::columns::id.asc())
                    .load(conn)?;
                for (group, row_id) in window.tab_groups.iter().zip(inserted_ids.iter()) {
                    tab_group_row_ids.insert(group.id, *row_id);
                }
            }

            let tabs: Vec<NewTab> = persisted_tabs
                .iter()
                .map(|tab| NewTab {
                    window_id,
                    custom_title: tab.custom_title.clone(),
                    // We only persist and restore the selected color here
                    // (the default color based on the pwd is separately persisted and then applied on-restore)
                    color: match tab.selected_color {
                        // Keep the column NULL for the common no-override case
                        SelectedTabColor::Unset => None,
                        _ => serde_yaml::to_string(&tab.selected_color).ok(),
                    },
                    tab_group_id: tab
                        .group_id
                        .and_then(|group_id| tab_group_row_ids.get(&group_id).copied()),
                    pinned: tab.pinned,
                })
                .collect();

            diesel::insert_into(schema::tabs::dsl::tabs)
                .values(tabs)
                .execute(conn)?;

            // Same ID issue as above.
            let tab_ids: Vec<i32> = schema::tabs::dsl::tabs
                .filter(schema::tabs::columns::window_id.eq(window_id))
                .select(schema::tabs::columns::id)
                .order(schema::tabs::columns::id.desc())
                .load(conn)?;

            // Since we retrieved the tab ids in descending order, we need to reverse them when we
            // iterate to restore the correct order.
            for (tab_id, tab) in tab_ids.iter().rev().zip(persisted_tabs) {
                let mut pane_nodes = VecDeque::new();
                pane_nodes.push_back(SaveAppStateNodeTraversal {
                    node: &tab.root,
                    flex: None,
                    parent_pane_node_id: None,
                });

                while !pane_nodes.is_empty() {
                    let SaveAppStateNodeTraversal {
                        node: pane_node,
                        flex,
                        parent_pane_node_id,
                    } = pane_nodes.pop_front().expect("Should have node");

                    // Skip leaves whose content types don't get a
                    // corresponding `pane_leaves` row on save. Otherwise the
                    // `pane_nodes` insert below would create an orphan row
                    // (is_leaf=true, but no matching row in `pane_leaves`),
                    // and `read_node` would fail to resolve the leaf on
                    // restore, causing the entire surrounding tab to be
                    // dropped. See `LeafContents::is_persisted`.
                    if !has_persisted_contents(pane_node) {
                        continue;
                    }

                    let is_leaf = matches!(pane_node, PaneNodeSnapshot::Leaf(_));
                    let new_pane_node = model::NewPaneNode {
                        tab_id: *tab_id,
                        parent_pane_node_id,
                        flex,
                        is_leaf,
                    };

                    diesel::insert_into(schema::pane_nodes::dsl::pane_nodes)
                        .values(new_pane_node)
                        .execute(conn)?;

                    // Same ID issue as above.
                    let pane_node_id = schema::pane_nodes::dsl::pane_nodes
                        .select(schema::pane_nodes::columns::id)
                        .order(schema::pane_nodes::columns::id.desc())
                        .first(conn)?;
                    match pane_node {
                        PaneNodeSnapshot::Branch(pane_group) => {
                            let new_pane_branch = model::NewPaneBranch {
                                pane_node_id,
                                horizontal: pane_group.direction == SplitDirection::Horizontal,
                            };
                            diesel::insert_into(schema::pane_branches::dsl::pane_branches)
                                .values(new_pane_branch)
                                .execute(conn)?;

                            for (flex, child_pane_node) in &pane_group.children {
                                pane_nodes.push_back(SaveAppStateNodeTraversal {
                                    node: child_pane_node,
                                    flex: Some(flex.0),
                                    parent_pane_node_id: Some(pane_node_id),
                                });
                            }
                        }
                        PaneNodeSnapshot::Leaf(pane) => {
                            save_pane_state(conn, pane_node_id, pane)?;
                        }
                    }
                }
            }
        }

        let new_app = NewApp { active_window_id };

        diesel::insert_into(schema::app::dsl::app)
            .values(new_app)
            .execute(conn)?;

        Ok(())
    })?;
    Ok(())
}

/// Saves the state of an individual pane, after the corresponding `pane_nodes` entry
/// has been written.
fn save_pane_state(
    conn: &mut SqliteConnection,
    id: i32,
    snapshot: &LeafSnapshot,
) -> Result<(), Error> {
    // The pane_leaves row must be inserted first to satisfy foreign key constraints on the
    // kind-specific tables.
    let kind = match &snapshot.contents {
        LeafContents::Terminal(_) => TERMINAL_PANE_KIND,
        LeafContents::Settings(_) => SETTINGS_PANE_KIND,
    };

    let leaf = model::NewPane {
        pane_node_id: id,
        kind: kind.into(),
        is_focused: snapshot.is_focused,
        custom_vertical_tabs_title: snapshot.custom_vertical_tabs_title.clone(),
    };

    diesel::insert_into(schema::pane_leaves::dsl::pane_leaves)
        .values(leaf)
        .execute(conn)?;

    match &snapshot.contents {
        LeafContents::Terminal(terminal_snapshot) => {
            let terminal = model::NewTerminalPane {
                id,
                uuid: terminal_snapshot.uuid.clone(),
                cwd: terminal_snapshot.cwd.clone(),
                is_active: terminal_snapshot.is_active,
                shell_launch_data: terminal_snapshot
                    .shell_launch_data
                    .as_ref()
                    .and_then(|shell| serde_json::to_string(shell).ok()),
            };

            diesel::insert_into(schema::terminal_panes::dsl::terminal_panes)
                .values(terminal)
                .execute(conn)?;
        }
        LeafContents::Settings(settings_pane_snapshot) => {
            let current_page = match settings_pane_snapshot {
                SettingsPaneSnapshot::Local { current_page, .. } => current_page,
            };

            let settings_pane = model::NewSettingsPane {
                id,
                current_page: current_page.to_string(),
            };

            diesel::insert_into(schema::settings_panes::dsl::settings_panes)
                .values(settings_pane)
                .execute(conn)?;
        }
    }

    Ok(())
}

fn save_project(conn: &mut SqliteConnection, project: Project) -> Result<()> {
    use schema::projects::dsl::*;

    diesel::insert_into(projects)
        .values(project.clone())
        .on_conflict(path)
        .do_update()
        .set(&project)
        .execute(conn)?;

    Ok(())
}

fn get_all_projects(conn: &mut SqliteConnection) -> Result<Vec<Project>, diesel::result::Error> {
    use schema::projects::dsl::*;

    Ok(projects
        .load_iter::<Project, DefaultLoadingMode>(conn)?
        .filter_map(|item| item.ok())
        .collect_vec())
}

fn delete_project(conn: &mut SqliteConnection, project_path: &str) -> Result<()> {
    use schema::projects::dsl::*;

    diesel::delete(projects.filter(path.eq(project_path))).execute(conn)?;

    Ok(())
}

fn get_all_ignored_suggestions(
    conn: &mut SqliteConnection,
) -> Result<Vec<(String, SuggestionType)>, diesel::result::Error> {
    use schema::ignored_suggestions::dsl::*;

    Ok(ignored_suggestions
        .select((suggestion, suggestion_type))
        .load::<(String, String)>(conn)?
        .into_iter()
        .filter_map(|(suggestion_text, suggestion_type_str)| {
            SuggestionType::from_str(&suggestion_type_str)
                .map(|parsed_suggestion_type| (suggestion_text, parsed_suggestion_type))
        })
        .collect())
}

fn add_ignored_suggestion(
    conn: &mut SqliteConnection,
    suggestion_text: String,
    suggestion_type_param: SuggestionType,
) -> Result<()> {
    use schema::ignored_suggestions::dsl::*;

    let new_suggestion = model::NewIgnoredSuggestion {
        suggestion: suggestion_text,
        suggestion_type: suggestion_type_param.as_str().to_string(),
    };

    diesel::insert_into(ignored_suggestions)
        .values(&new_suggestion)
        .on_conflict((suggestion, suggestion_type))
        .do_nothing()
        .execute(conn)?;

    Ok(())
}

fn remove_ignored_suggestion(
    conn: &mut SqliteConnection,
    suggestion_text: String,
    suggestion_type_param: SuggestionType,
) -> Result<()> {
    use schema::ignored_suggestions::dsl::*;

    diesel::delete(
        ignored_suggestions.filter(
            suggestion
                .eq(suggestion_text)
                .and(suggestion_type.eq(suggestion_type_param.as_str())),
        ),
    )
    .execute(conn)?;

    Ok(())
}

fn read_root_node(conn: &mut SqliteConnection, tab_id_val: i32) -> Result<PaneNodeSnapshot> {
    use schema::pane_nodes::dsl::*;

    let pane_node: model::PaneNode = schema::pane_nodes::dsl::pane_nodes
        .filter(tab_id.eq(tab_id_val))
        .filter(parent_pane_node_id.is_null())
        .first(conn)?;
    read_node(conn, pane_node)
}

/// Reads a saved node back into a snapshot.
fn read_node(conn: &mut SqliteConnection, node: model::PaneNode) -> Result<PaneNodeSnapshot> {
    match node.is_leaf {
        true => {
            let pane = schema::pane_leaves::dsl::pane_leaves
                .filter(schema::pane_leaves::columns::pane_node_id.eq(node.id))
                .first::<model::PaneLeaf>(conn)?;

            let contents = match pane.kind.as_ref() {
                TERMINAL_PANE_KIND => {
                    let terminal_pane = schema::terminal_panes::dsl::terminal_panes
                        .find(node.id)
                        .select(model::TerminalPane::as_select())
                        .first(conn)?;

                    let shell_launch_data: Option<ShellLaunchData> = terminal_pane
                        .shell_launch_data
                        .and_then(|shell_str| serde_json::from_str(&shell_str).ok());
                    LeafContents::Terminal(TerminalPaneSnapshot {
                        uuid: terminal_pane.uuid,
                        cwd: terminal_pane.cwd,
                        is_active: terminal_pane.is_active,
                        shell_launch_data,
                    })
                }
                SETTINGS_PANE_KIND => {
                    let settings_pane = schema::settings_panes::dsl::settings_panes
                        .find(node.id)
                        .select(model::SettingsPane::as_select())
                        .first(conn)?;

                    let current_page = SettingsSection::from_str(&settings_pane.current_page)
                        .ok()
                        .unwrap_or_default();
                    LeafContents::Settings(SettingsPaneSnapshot::Local {
                        current_page,
                        search_query: None,
                    })
                }
                other => bail!("Unrecognized pane kind: {other}"),
            };

            Ok(PaneNodeSnapshot::Leaf(LeafSnapshot {
                is_focused: pane.is_focused,
                custom_vertical_tabs_title: pane.custom_vertical_tabs_title,
                contents,
            }))
        }
        false => {
            let pane_branch = schema::pane_branches::dsl::pane_branches
                .filter(schema::pane_branches::columns::pane_node_id.eq(node.id))
                .first::<model::PaneBranch>(conn)?;

            let child_nodes = schema::pane_nodes::dsl::pane_nodes
                .filter(schema::pane_nodes::columns::parent_pane_node_id.eq(node.id))
                .order(schema::pane_nodes::columns::id.asc())
                .load::<model::PaneNode>(conn)?;

            let mut children = Vec::new();
            for child_node in child_nodes {
                let flex = PaneFlex(child_node.flex.unwrap_or(1.));
                children.push((flex, read_node(conn, child_node)?));
            }

            let direction = match pane_branch.horizontal {
                true => SplitDirection::Horizontal,
                false => SplitDirection::Vertical,
            };
            Ok(match children.len() {
                0 => bail!("Split pane {} has no children", node.id),
                1 => children.remove(0).1,
                _ => PaneNodeSnapshot::Branch(BranchSnapshot {
                    direction,
                    children,
                }),
            })
        }
    }
}

fn read_sqlite_data(conn: &mut SqliteConnection) -> Result<PersistedData, Error> {
    conn.transaction(|conn| {
        use schema::windows::dsl::*;

        let active_window_id = schema::app::dsl::app
            .select(schema::app::dsl::active_window_id)
            .first::<Option<i32>>(conn)
            .optional()?
            .flatten();
        let db_windows = windows.select(Window::as_select()).load::<Window>(conn)?;

        let mut active_window_index: Option<usize> = None;

        let db_tabs = Tab::belonging_to(&db_windows)
            .order_by(schema::tabs::columns::id.asc())
            .load::<Tab>(conn)?
            .grouped_by(&db_windows);

        let db_tab_groups = TabGroup::belonging_to(&db_windows)
            .order_by(schema::tab_groups::columns::id.asc())
            .load::<TabGroup>(conn)?
            .grouped_by(&db_windows);

        let saved_windows: Vec<_> = db_windows
            .into_iter()
            .enumerate()
            .zip(db_tabs)
            .zip(db_tab_groups)
            .map(
                |(((idx, window), tabs_for_window), tab_groups_for_window)| {
                    // Mint a fresh `TabGroupId` per row and build a `row id -> TabGroupId`
                    // map so tabs can be reattached to their group below.
                    let mut tab_group_id_by_row_id: HashMap<i32, TabGroupId> = HashMap::new();
                    let mut tab_groups_snapshots: Vec<TabGroupSnapshot> = Vec::new();
                    for group in tab_groups_for_window {
                        let tab_group_id = TabGroupId::new();
                        tab_group_id_by_row_id.insert(group.id, tab_group_id);
                        let color = group
                            .color
                            .as_deref()
                            .and_then(|s| serde_yaml::from_str::<SelectedTabColor>(s).ok())
                            .unwrap_or_default();
                        tab_groups_snapshots.push(TabGroupSnapshot {
                            id: tab_group_id,
                            name: group.name,
                            color,
                            collapsed: group.collapsed,
                            pinned: group.pinned,
                        });
                    }
                    let original_tab_index = usize::try_from(window.active_tab_index).unwrap_or(0);
                    let mut tab_index = 0;
                    let saved_tabs: Vec<_> = tabs_for_window
                        .into_iter()
                        .enumerate()
                        .filter_map(|(idx, tab)| {
                            let root = match read_root_node(conn, tab.id) {
                                Ok(root) => root,
                                Err(err) => {
                                    report_error!(err.context(format!(
                                        "Failed to restore panes for tab {}; skipping it",
                                        tab.id
                                    )));
                                    mark_session_restore_incomplete();
                                    return None;
                                }
                            };
                            if idx < original_tab_index {
                                tab_index += 1;
                            }
                            let group_id = tab
                                .tab_group_id
                                .and_then(|row_id| tab_group_id_by_row_id.get(&row_id).copied());
                            Some(TabSnapshot {
                                root,
                                custom_title: tab.custom_title,
                                default_directory_color: None,
                                selected_color: tab
                                    .color
                                    .as_deref()
                                    .and_then(|s| {
                                        serde_yaml::from_str::<SelectedTabColor>(s).ok().or_else(
                                            || {
                                                // Fall back to the old format which stored a bare AnsiColorIdentifier
                                                serde_yaml::from_str::<AnsiColorIdentifier>(s)
                                                    .ok()
                                                    .map(SelectedTabColor::Color)
                                            },
                                        )
                                    })
                                    .unwrap_or_default(),

                                group_id,
                                pinned: tab.pinned,
                            })
                        })
                        .collect();

                    if active_window_id
                        .map(|window_id| window.id == window_id)
                        .unwrap_or(false)
                    {
                        active_window_index = Some(idx);
                    }

                    let tab_index = tab_index.min(saved_tabs.len().saturating_sub(1));

                    let fullscreen_state_val =
                        FullscreenState::from_i32(window.fullscreen_state).unwrap_or_default();

                    // The origin and size of the bound should be all null or all non-null.
                    // Reject bounds smaller than the platform minimum window size so users
                    // with already-corrupted window bounds (see GH#10083) restore to
                    // default geometry instead of a sliver.
                    let bounds = match (
                        window.window_width,
                        window.window_height,
                        window.origin_x,
                        window.origin_y,
                    ) {
                        (Some(mut width), Some(mut height), Some(x), Some(y))
                            if width >= MIN_WINDOW_WIDTH && height >= MIN_WINDOW_HEIGHT =>
                        {
                            // When fullscreen or maximized, the `inner_size` we snapshotted will be the
                            // size of the full screen. This will cause problems with winit. When you set
                            // maximized/fullscreen, setting the inner_size will by the size the window
                            // takes _after_ the user toggles _out_ of fullscreen/maximized. Therefore, we
                            // don't want to set the size to take the full screen because the window will
                            // appear to remain in maximized/fullscreen. We multiply each dimension by 0.8
                            // to prevent taking the full screen while choosing a reasonable size.
                            if !cfg!(target_os = "macos")
                                && fullscreen_state_val != FullscreenState::Normal
                            {
                                width *= 0.8;
                                height *= 0.8;
                            }
                            Some(RectF::new(
                                Vector2F::new(x, y),
                                Vector2F::new(width, height),
                            ))
                        }
                        _ => None,
                    };

                    WindowSnapshot {
                        tabs: saved_tabs,
                        active_tab_index: tab_index,
                        quake_mode: window.quake_mode,
                        bounds,
                        universal_search_width: window.universal_search_width,

                        vertical_tabs_panel_open: window.vertical_tabs_panel_open,
                        fullscreen_state: fullscreen_state_val,

                        tab_groups: tab_groups_snapshots,
                    }
                },
            )
            .collect();

        let block_lists = Arc::new(get_all_restored_blocks(conn)?);
        let app_state = AppState {
            windows: saved_windows,
            active_window_index,
            block_lists,
        };
        let command_history = schema::commands::dsl::commands
            .order(schema::commands::columns::id.desc())
            .load_iter::<model::Command, DefaultLoadingMode>(conn)?
            .filter_map(Result::ok)
            .map(PersistedCommand::from)
            .collect();
        Ok(PersistedData {
            app_state,
            command_history,
            projects: get_all_projects(conn)?,
            ignored_suggestions: get_all_ignored_suggestions(conn)?,
        })
    })
}

impl From<StartedCommandMetadata> for model::NewCommand {
    fn from(metadata: StartedCommandMetadata) -> Self {
        Self {
            command: metadata.command,
            exit_code: None,
            start_ts: metadata.start_ts.map(|ts| ts.naive_utc()),
            completed_ts: None,
            pwd: metadata.pwd,
            shell: metadata.shell,
            username: metadata.username,
            hostname: metadata.hostname,
            session_id: metadata.session_id.and_then(|id| {
                // The `SessionID` is a wrapper around a `u64`. However diesel only allows
                // writing signed values for sqlite, which means we must convert it into an `i64`.
                // This is a shortcoming of how we represent the `SessionID`: we aren't guaranteed
                // (from a type safety perspective) that we can write it into SQLite. This is
                // another reason why the `SessionID` should be created within Rust and then passed
                // to our bootstrap scripts instead of the other way around: it would allow us to
                // create a random ID that could either be a `u16` or a `u32`.
                let id: u64 = id.into();
                id.try_into().ok()
            }),
            git_branch: metadata.git_branch,
        }
    }
}

fn insert_command(
    conn: &mut SqliteConnection,
    command_metadata: StartedCommandMetadata,
) -> Result<(), Error> {
    use schema::commands::dsl::*;

    conn.transaction::<(), Error, _>(|conn| {
        let command_count: i64 = commands.count().first(conn)?;
        if command_count == COMMANDS_COUNT_LIMIT {
            let oldest_command_id: i32 =
                commands.select(id).order(id.asc()).limit(1).first(conn)?;
            diesel::delete(commands.filter(id.eq(oldest_command_id))).execute(conn)?;
        }

        let new_command: NewCommand = command_metadata.into();
        diesel::insert_into(schema::commands::dsl::commands)
            .values(new_command)
            .execute(conn)?;
        Ok(())
    })
}

fn update_finished_command(
    conn: &mut SqliteConnection,
    completed_command: FinishedCommandMetadata,
) -> Result<(), Error> {
    use schema::commands::dsl::*;

    let completed_command_session_id: Option<i64> =
        completed_command.session_id.as_u64().try_into().ok();

    conn.transaction::<(), Error, _>(|conn| {
        diesel::update(commands)
            .filter(start_ts.eq(Some(completed_command.start_ts.naive_utc())))
            .filter(session_id.eq(completed_command_session_id))
            .set((
                exit_code.eq(completed_command.exit_code.value()),
                completed_ts.eq(completed_command.completed_ts.naive_utc()),
            ))
            .execute(conn)?;
        Ok(())
    })
}

#[cfg(test)]
#[path = "sqlite_tests.rs"]
mod tests;

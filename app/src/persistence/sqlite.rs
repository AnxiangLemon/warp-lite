mod snapshot;
mod writer;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};

use anyhow::{Context, Result, anyhow};
use diesel::connection::{DefaultLoadingMode, SimpleConnection};
use diesel::result::Error;
use diesel::sqlite::SqliteConnection;
use diesel::{Connection, ExpressionMethods, QueryDsl, RunQueryDsl};
use libsqlite3_sys as sqlite3;
use warp_errors::report_error;

use self::snapshot::read_app_state;
use self::writer::start_writer;
use super::model::{self, Project};
use super::{PersistedData, WriterHandles, schema};
use crate::safe_info;
use crate::suggestions::ignored_suggestions_model::SuggestionType;
use crate::terminal::history::PersistedCommand;

const TERMINAL_DATABASE_FILE_NAME: &str = "terminal.sqlite3";

static INITIALIZED_DATABASE_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Opens the terminal database, reads saved state and starts the writer thread.
#[tracing::instrument(name = "persistence::initialize", skip_all)]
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
            // Keep logger panics from unwinding through SQLite.
            let _ = panic::catch_unwind(|| {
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

/// Report a database error and additional context for debugging.
fn report_db_error(err_kind: &str, err: anyhow::Error, database_path: &Path) {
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

fn get_all_projects(conn: &mut SqliteConnection) -> Result<Vec<Project>, diesel::result::Error> {
    use schema::projects::dsl::*;

    Ok(projects
        .load_iter::<Project, DefaultLoadingMode>(conn)?
        .filter_map(Result::ok)
        .collect())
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

fn read_sqlite_data(conn: &mut SqliteConnection) -> Result<PersistedData, Error> {
    conn.transaction(|conn| {
        let app_state = read_app_state(conn)?;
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

#[cfg(test)]
#[path = "sqlite_tests.rs"]
mod tests;

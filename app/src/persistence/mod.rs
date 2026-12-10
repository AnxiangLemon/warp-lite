mod block_list;
pub mod commands;
mod sqlite;

pub use persistence::{model, schema};

#[cfg(feature = "integration_tests")]
pub mod testing;

use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::thread::JoinHandle;

use chrono::{DateTime, Local};
use instant::Instant;
pub use sqlite::{database_file_path, establish_ro_connection, initialize};
use warp_core::command::ExitCode;
use warp_errors::report_error;
use warpui::{Entity, SingletonEntity};

use self::model::Project;
use crate::app_state::AppState;
use crate::suggestions::ignored_suggestions_model::SuggestionType;
use crate::terminal::history::PersistedCommand;
use crate::terminal::model::block::SerializedBlock;
use crate::terminal::model::session::SessionId;
/// Holds interfaces to the writer thread.
pub struct WriterHandles {
    pub handle: JoinHandle<()>,
    pub sender: SyncSender<ModelEvent>,
}

/// Model for interacting with the writer thread.
pub struct PersistenceWriter {
    writer: Option<WriterHandles>,
}

impl PersistenceWriter {
    pub fn new(writer: Option<WriterHandles>) -> Self {
        Self { writer }
    }

    /// Sending half for sending model updates to the persistence writer thread.
    pub fn sender(&self) -> Option<SyncSender<ModelEvent>> {
        self.writer.as_ref().map(|writer| writer.sender.clone())
    }

    /// Synchronously terminate the SQLite writer thread.
    pub fn terminate(&mut self) {
        if let Some(WriterHandles { handle, sender }) = self.writer.take() {
            let start = Instant::now();
            if let Err(err) = sender.send(ModelEvent::Terminate) {
                report_error!(
                    anyhow::Error::new(err).context("Could not terminate SQLite writer thread")
                );
            }
            if handle.join().is_err() {
                report_error!("SQLite writer thread panicked");
            }
            log::info!("Shut down SQLite writer in {:?}", start.elapsed());
        }
    }
}

impl Drop for PersistenceWriter {
    fn drop(&mut self) {
        self.terminate();
    }
}

impl Entity for PersistenceWriter {
    type Event = ();
}

impl SingletonEntity for PersistenceWriter {}

pub struct PersistedData {
    pub app_state: AppState,
    pub command_history: Vec<PersistedCommand>,
    pub projects: Vec<Project>,
    pub ignored_suggestions: Vec<(String, SuggestionType)>,
}

#[derive(Clone, Debug)]
pub struct BlockCompleted {
    pub pane_id: Vec<u8>,
    /// Indicates if the block was created locally (e.g. not in a remote session)
    pub is_local: bool,
    pub block: Arc<SerializedBlock>,
}

#[derive(Debug)]
pub struct StartedCommandMetadata {
    pub command: String,
    pub start_ts: Option<DateTime<Local>>,
    pub pwd: Option<String>,
    pub shell: Option<String>,
    pub username: Option<String>,
    pub hostname: Option<String>,
    pub session_id: Option<SessionId>,
    pub git_branch: Option<String>,
}

#[derive(Debug)]
pub struct FinishedCommandMetadata {
    pub exit_code: ExitCode,
    pub start_ts: DateTime<Local>,
    pub completed_ts: DateTime<Local>,
    pub session_id: SessionId,
}

pub enum ModelEvent {
    SaveBlock(BlockCompleted),
    DeleteBlocks(Vec<u8>),
    Snapshot(AppState),
    InsertCommand {
        metadata: StartedCommandMetadata,
    },
    UpdateFinishedCommand {
        metadata: FinishedCommandMetadata,
    },
    /// Close the SQLite writer thread when the app is about to quit.
    Terminate,

    UpsertProject {
        project: Project,
    },
    DeleteProject {
        path: String,
    },
    AddIgnoredSuggestion {
        suggestion: String,
        suggestion_type: SuggestionType,
    },
    RemoveIgnoredSuggestion {
        suggestion: String,
        suggestion_type: SuggestionType,
    },
}

impl std::fmt::Debug for ModelEvent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::SaveBlock(..) => "SaveBlock",
            Self::DeleteBlocks(..) => "DeleteBlocks",
            Self::Snapshot(..) => "Snapshot",
            Self::InsertCommand { .. } => "InsertCommand",
            Self::UpdateFinishedCommand { .. } => "UpdateFinishedCommand",
            Self::Terminate => "Terminate",
            Self::UpsertProject { .. } => "UpsertProject",
            Self::DeleteProject { .. } => "DeleteProject",
            Self::AddIgnoredSuggestion { .. } => "AddIgnoredSuggestion",
            Self::RemoveIgnoredSuggestion { .. } => "RemoveIgnoredSuggestion",
        };
        formatter.write_str(name)
    }
}

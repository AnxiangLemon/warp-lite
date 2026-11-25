//! Docker-sandbox-specific shell-starter types and helpers.
//!
//! This module owns everything specific to running a Warp shell inside a
//! `sbx`-managed Docker sandbox: the [`DockerSandboxShellStarter`] that
//! carries per-instance state, the host-side mount-point layout, and the
//! `sbx` binary resolution logic.
//!
//! The generic [`super::shell::ShellStarter`] enum references
//! [`DockerSandboxShellStarter`] from its `DockerSandbox` variant, but the
//! bulk of the sandbox-specific surface lives here so `shell.rs` can stay
//! focused on the cross-shell abstraction.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use futures::FutureExt as _;
use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use warp_core::SessionId;
use warpui::{AppContext, SingletonEntity as _};

use super::shell::DirectShellStarter;
use crate::terminal::local_shell::LocalShellState;
use crate::terminal::shell::ShellType;
use crate::util::path::{resolve_executable, resolve_executable_in_path};

/// Wraps a [`DirectShellStarter`] and adds Docker-sandbox-specific parameters.
///
/// Each instance carries a unique `sandbox_id` so multiple Warp panes can run
/// independent sandboxes concurrently without colliding on container name or
/// on the host-side init / workspace mount directories. The base Docker image
/// is threaded down from the AvailableShell used to initialize this starter
/// so that [`super::unix::spawn`] can pass it to `sbx run` via the
/// `--template` flag.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerSandboxShellStarter {
    pub direct: DirectShellStarter,
    /// Base Docker image for the sandbox. `None` means "use sbx's default
    /// image".
    pub base_image: Option<String>,
    /// Unique per-instance ID used to derive the container name and host mount
    /// paths. Generated at construction time; see [`Self::new`].
    pub sandbox_id: String,
    /// The client-generated session ID injected into this sandbox's init script.
    pub session_id: SessionId,
}

impl DockerSandboxShellStarter {
    /// Construct a new starter with a freshly generated `sandbox_id`.
    pub fn new(direct: DirectShellStarter, base_image: Option<String>) -> Self {
        // Short random ID — 8 hex chars (32 bits) is plenty for realistic
        // concurrent sandbox counts and keeps container names readable.
        let sandbox_id = format!("{:08x}", rand::random::<u32>());
        let session_id = direct.session_id();
        Self {
            direct,
            base_image,
            sandbox_id,
            session_id,
        }
    }

    pub fn shell_type(&self) -> ShellType {
        self.direct.shell_type()
    }

    pub fn logical_shell_path(&self) -> &Path {
        self.direct.logical_shell_path()
    }

    pub fn display_name(&self) -> &str {
        self.direct.display_name()
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }
}

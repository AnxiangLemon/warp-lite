use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use itertools::Itertools as _;
use repo_metadata::repositories::DetectedRepositories;
use uuid::Uuid;
use warp_util::local_or_remote_path::LocalOrRemotePath;
use warpui::{AppContext, Entity, SingletonEntity};

use super::MCPProvider;
use super::file_mcp_watcher::FileMCPConfigDiagnostic;
use crate::ai::mcp::templatable_installation::TemplatableMCPServerInstallation;
use crate::warp_managed_paths_watcher::warp_managed_mcp_config_path;

/// Singleton model to manage file-based MCP servers.
#[derive(Default)]
pub struct FileBasedMCPManager {
    /// File-based MCP server installations detected from config files.
    /// Keyed by a consistent hash of the server's name, JSON template, and variable values.
    file_based_servers: HashMap<u64, TemplatableMCPServerInstallation>,
    /// Reverse mapping: logical root path → provider → set of server hashes.
    file_based_servers_by_root: HashMap<PathBuf, HashMap<MCPProvider, HashSet<u64>>>,
    /// UUIDs that were actually auto-start requested while parsing each `(root, provider)`.
    /// They are temporarily stored here and removed to emit FileBasedMCPManagerEvent::CloudEnvMcpScanComplete
    pending_scan_auto_started_servers_by_root:
        HashMap<PathBuf, HashMap<MCPProvider, HashSet<Uuid>>>,
    /// Latest read or parse diagnostic for each config path.
    ///
    /// This lives beside the parsed server snapshot rather than in a frontend:
    /// an invalid update preserves the last-known-good servers while any
    /// consumer can query the current config health. A successful parse or
    /// removal clears the diagnostic for that path.
    config_diagnostics_by_path: HashMap<PathBuf, FileMCPConfigDiagnostic>,
    /// The TUI scans its global config before login so it can render config
    /// health immediately, but starting servers before authentication would
    /// expose tools and begin OAuth before the session is ready. Hold global
    /// Warp servers until the TUI login flow explicitly activates them.
    defer_global_warp_autostart: bool,
    /// Whether deferred global Warp servers may now be started.
    global_warp_servers_activated: bool,
}

impl FileBasedMCPManager {
    /// Get file-based MCP servers in scope for the given current working directory.
    pub fn get_servers_for_working_directory(
        &self,
        cwd: &Path,
        app: &AppContext,
    ) -> Vec<&TemplatableMCPServerInstallation> {
        let repo_root = DetectedRepositories::as_ref(app)
            .get_root_for_path(&LocalOrRemotePath::Local(cwd.to_path_buf()))
            .and_then(|r| PathBuf::try_from(r).ok());
        let candidate_roots = [dirs::home_dir(), repo_root];

        let mut servers = Vec::new();
        for root in candidate_roots.into_iter().flatten() {
            // Get user and project-scoped MCP servers from all providers for the given cwd.
            if let Some(provider_map) = self.file_based_servers_by_root.get(&root) {
                for hash_set in provider_map.values() {
                    servers.extend(
                        hash_set
                            .iter()
                            .filter_map(|h| self.file_based_servers.get(h)),
                    );
                }
            }
        }
        servers
    }

    /// Returns `true` if the server identified by `hash` is referenced from the global
    /// Warp config (`~/.warp/.mcp.json`). Global Warp servers always auto-spawn.
    fn is_global_warp_server(&self, hash: u64) -> bool {
        self.file_based_servers_by_root
            .iter()
            .any(|(root_path, provider_map)| {
                Self::is_global_warp_root(root_path)
                    && provider_map
                        .get(&MCPProvider::Warp)
                        .is_some_and(|hashes| hashes.contains(&hash))
            })
    }

    fn is_global_warp_root(root_path: &Path) -> bool {
        warp_managed_mcp_config_path().is_some_and(|path| root_path == path.root_path.as_path())
    }

    pub fn get_hash_by_uuid(&self, installation_uuid: Uuid) -> Option<u64> {
        self.file_based_servers
            .iter()
            .find(|(_, server)| server.uuid() == installation_uuid)
            .map(|(hash, _)| *hash)
    }
    /// Returns owned snapshots of every current file-config diagnostic.
    #[cfg(test)]
    pub fn config_diagnostics(&self) -> Vec<FileMCPConfigDiagnostic> {
        self.config_diagnostics_by_path
            .values()
            .cloned()
            .sorted_by(|left, right| {
                left.config_path.cmp(&right.config_path).then_with(|| {
                    provider_sort_key(left.provider).cmp(&provider_sort_key(right.provider))
                })
            })
            .collect()
    }

    #[cfg(test)]
    pub fn global_warp_servers(&self) -> Vec<&TemplatableMCPServerInstallation> {
        self.file_based_servers
            .iter()
            .filter(|(hash, _)| self.is_global_warp_server(**hash))
            .map(|(_, installation)| installation)
            .collect()
    }

    /// Returns a file-based installation by its stable content hash.
    #[cfg(test)]
    pub fn installation_by_hash(&self, hash: u64) -> Option<&TemplatableMCPServerInstallation> {
        self.file_based_servers.get(&hash)
    }

    /// Returns the directory a file-based MCP installation should be spawned from
    /// when its config does not specify `working_directory`.
    ///
    /// The spawn root is the directory the config was discovered in, with one
    /// exception: global Warp installs are discovered in `~/.warp*/`, which
    /// isn't a useful cwd for spawned processes, so they are remapped to the
    /// home directory instead.
    /// - Project-scoped installations: the repo root.
    /// - Global installations (`~/.warp/.mcp.json`, `~/.claude.json`, etc.): the
    ///   home directory.
    ///
    /// If the installation is referenced from multiple roots, the lexicographically
    /// smallest is returned for determinism. Returns `None` for installations that
    /// are not tracked by `FileBasedMCPManager` (e.g. cloud-templated installs).
    pub fn spawn_root_for_installation(&self, uuid: Uuid) -> Option<PathBuf> {
        let hash = self.get_hash_by_uuid(uuid)?;
        let discovery_root = self
            .file_based_servers_by_root
            .iter()
            .filter(|(_, provider_map)| provider_map.values().any(|hashes| hashes.contains(&hash)))
            .map(|(root, _)| root.clone())
            .sorted()
            .next()?;

        // Global Warp installs live under `~/.warp*/`, which is internal Warp
        // state rather than a meaningful working directory. Map them to the
        // home dir so all global installs (Warp and third-party) share a
        // consistent cwd.
        if self.is_global_warp_server(hash) {
            return dirs::home_dir().or(Some(discovery_root));
        }
        Some(discovery_root)
    }
}

#[cfg(test)]
fn provider_sort_key(provider: MCPProvider) -> u8 {
    match provider {
        MCPProvider::Warp => 0,
        MCPProvider::Claude => 1,
        MCPProvider::Codex => 2,
        MCPProvider::Agents => 3,
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct CloudEnvMcpScanServer {
    pub uuid: Uuid,
    pub name: String,
    pub provider: MCPProvider,
    pub hash: u64,
    pub auto_start_eligible: bool,
}
pub enum FileBasedMCPManagerEvent {
    ServersChanged,
    ConfigDiagnosticChanged,
    SpawnServers {
        installations: Vec<TemplatableMCPServerInstallation>,
    },
    DespawnServers {
        installation_uuids: Vec<Uuid>,
    },
    PurgeCredentials {
        installation_hashes: Vec<u64>,
    },
    CloudEnvMcpScanComplete {
        repo_path: PathBuf,
        #[allow(dead_code)]
        detected_servers: Vec<CloudEnvMcpScanServer>,
        wait_server_uuids: Vec<Uuid>,
    },
}

impl Entity for FileBasedMCPManager {
    type Event = FileBasedMCPManagerEvent;
}

impl SingletonEntity for FileBasedMCPManager {}

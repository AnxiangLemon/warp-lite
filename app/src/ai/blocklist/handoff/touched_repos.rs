//! Touched-workspace derivation for local-to-cloud handoff (REMOTE-1486).
//!
//! Given an [`AIConversation`] (or the flat list of paths extracted from one) and
//! the user's currently-known cloud agent environments, this module produces:
//!
//! 1. The flat set of filesystem paths an agent run has touched, walked off the
//!    conversation's action history and the per-exchange `working_directory`
//!    (see [`extract_paths_from_conversation`]).
//! 2. A [`TouchedWorkspace`] enumerating the distinct git repos and orphan files the
//!    local agent has touched. Each repo carries a parsed `repo_id` (`<owner>/<repo>`)
//!    derived from its `origin` remote URL, fetched via an async `git` invocation so
//!    derivation never blocks the UI thread.
//! 3. A repo-aware default environment selection that layers on top of the existing
//!    cloud-agent setup recency-sort.
//!
//! Path extraction is sync and pure (no I/O), and the workspace derivation is async
//! (one `git remote get-url origin` per unique repo). Callers run them in sequence
//! off the main thread; see `app/src/workspace/view.rs::start_local_to_cloud_handoff`.

// --- Path extraction from `AIConversation` ---
//
// Walks an [`AIConversation`] and collects the filesystem paths the local agent
// actually wrote to, plus the per-exchange `working_directory`. The output
// feeds [`derive_touched_workspace`], which groups paths by enclosing `.git`
// repo and produces the [`TouchedWorkspace`] the orchestrator uploads from.
//
// Read-only actions (`ReadFiles`, `Grep`, `FileGlob*`, `SearchCodebase`,
// `InsertCodeReviewComments`) are intentionally NOT walked. The handoff
// snapshot uploads orphan-file contents verbatim, so including a read-only
// reference like `~/.ssh/id_rsa` would leak unrelated local files into the
// cloud agent. Limiting the walk to writes (`RequestFileEdits`,
// `UploadArtifact`) keeps the snapshot to files the user knowingly let the
// agent author. Repos the agent only browsed are still discoverable through
// the per-exchange cwd, which is captured below.
//
// `Path::is_absolute()` paths pass through unchanged; relative paths are
// resolved against the exchange's `working_directory` (and dropped when there
// is no cwd to resolve against). Empty entries are dropped.
//
// Cost is bounded by walking only the [`MAX_TOOL_CALLS_TO_SCAN`] most recent
// action results across all exchanges. Older actions are skipped under the
// assumption that the workspace state the user wants to hand off is dominated
// by recent work; this keeps very long conversations from paying an unbounded
// per-handoff scan cost.

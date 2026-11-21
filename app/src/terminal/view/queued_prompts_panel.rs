//! Multi-prompt queue panel rendered between the warping indicator and the input editor in
//! [`TerminalView`].
//!
//! Reads from the `QueuedQueryModel` singleton (keyed by `AIConversationId`) for the queue of the
//! currently-active conversation in its parent terminal view, looked up via
//! [`BlocklistAIHistoryModel::active_conversation_id`]. Tracks panel-only UI state (collapse,
//! hover, drag) locally. Emits high-level events for immediate submission, deletion, and edit
//! completion, which the host uses to submit or update the input editor.

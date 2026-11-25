//! Frontend-independent preparation for restoring an agent conversation into a terminal block
//! list.
//!
//! Restoration first rebuilds persisted command blocks in the terminal model, filters the
//! conversation down to agent exchanges that should be visible, and determines where each
//! exchange belongs relative to those command blocks. The resulting
//! [`ConversationBlockRestorationPlan`] lets GUI and TUI consumers create their own agent-block
//! views without duplicating command restoration or placement logic.

use chrono::{DateTime, Local};

use crate::ai::agent::AIAgentExchange;
use crate::ai::agent::conversation::AIConversation;
use crate::terminal::TerminalModel;
use crate::terminal::model::block::SerializedBlockListItem;
use crate::terminal::model::terminal_model::BlockIndex;
use crate::terminal::view::blocklist_filter::exchanges_for_blocklist;

#[cfg(test)]
#[path = "conversation_restoration_tests.rs"]
mod tests;

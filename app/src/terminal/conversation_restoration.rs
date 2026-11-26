//! Frontend-independent preparation for restoring an agent conversation into a terminal block
//! list.
//!
//! Restoration first rebuilds persisted command blocks in the terminal model, filters the
//! conversation down to agent exchanges that should be visible, and determines where each
//! exchange belongs relative to those command blocks. The resulting
//! [`ConversationBlockRestorationPlan`] lets GUI and TUI consumers create their own agent-block
//! views without duplicating command restoration or placement logic.

#[cfg(test)]
#[path = "conversation_restoration_tests.rs"]
mod tests;

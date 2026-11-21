//! Modal for customizing the agent input footer chip layout.
//!
//! Uses the shared [`ChipConfigurator`] with `LeftRightZones` layout to let users
//! drag/drop chips between left, right, and unused banks.

/// Controls which set of items and settings the editor modal operates on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentToolbarEditorMode {
    #[default]
    AgentView,
    CLIAgent,
}

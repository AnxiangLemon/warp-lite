//! Utilities for notebook keybindings.

use warpui::{Entity, SingletonEntity};

use crate::util::bindings::{CustomAction, custom_tag_to_keystroke};

/// Cache of keybindings used in notebooks.
pub struct NotebookKeybindings {
    // Cache of editable keybinding names, to render in tooltips. This cache is necessary because
    // looking up a keybinding requires a [`AppContext`], so it can't be done when
    // rendering.
    //
    // Inspired by https://github.com/warpdotdev/warp-internal/pull/5676 (see the `Workspace` view)
    run_commands_keybinding: Option<String>,
}

impl NotebookKeybindings {
    /// Display label for the keybinding to run commands in a notebook.
    pub fn run_commands_keybinding(&self) -> Option<String> {
        self.run_commands_keybinding.clone()
    }
}

impl Entity for NotebookKeybindings {
    type Event = ();
}

impl SingletonEntity for NotebookKeybindings {}

/// The keybinding label to display for a [`CustomAction`].
pub fn custom_action_to_display(action: CustomAction) -> Option<String> {
    custom_tag_to_keystroke(action.into()).map(|keystroke| keystroke.displayed())
}

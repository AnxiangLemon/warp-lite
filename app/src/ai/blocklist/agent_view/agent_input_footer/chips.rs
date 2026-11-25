use warpui::{ModelHandle, ViewContext, ViewHandle};

use super::{AgentInputFooter, AgentInputFooterEvent};
use crate::context_chips::display_chip::{DisplayChip, GitLineChanges, PromptDisplayChipEvent};
use crate::context_chips::prompt_type::PromptType;
use crate::context_chips::{ChipResult, git_line_changes_from_chips};

impl AgentInputFooter {
    /// Returns `true` if `DisplayChip`s should be recreated based on updated metadata values.
    ///
    /// This is basically cargo-culted from the equivalent logic in `PromptDisplay`, pared down to
    /// only the chip types that we care about in the AgentView input.
    fn check_if_chip_values_have_changed(
        existing_chips: &[ViewHandle<DisplayChip>],
        new_chips: &[ChipResult],
        ctx: &mut ViewContext<Self>,
    ) -> bool {
        existing_chips.len() != new_chips.len()
            || new_chips.iter().enumerate().any(|(i, chip_result)| {
                let existing_chip = &existing_chips[i];
                existing_chip.read(ctx, |chip, _| {
                    chip.value() != chip_result.value()
                        || chip.chip_kind() != chip_result.kind()
                        || chip.on_click_values() != chip_result.on_click_values()
                })
            })
    }
}

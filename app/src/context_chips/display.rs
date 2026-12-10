use std::sync::Arc;

use warpui::elements::{
    ChildView, Clipped, Container, CrossAxisAlignment, Element, Flex, MainAxisAlignment,
    MainAxisSize, ParentElement, Wrap,
};
use warpui::{
    AppContext, Entity, FocusContext, ModelHandle, SingletonEntity, TypedActionView, View,
    ViewContext, ViewHandle,
};

use super::ChipResult;
use super::current_prompt::CurrentPrompt;
use super::display_chip::{DisplayChip, DisplayChipConfig, PromptDisplayChipEvent};
use super::prompt_snapshot::PromptSnapshot;
use crate::completer::SessionContext;
use crate::context_chips::display_chip::{DisplayChipAction, PromptChipShellCommand};
use crate::settings::InputSettings;
use crate::terminal::input::MenuPositioningProvider;
use crate::terminal::model_events::ModelEventDispatcher;

/// Enum introduced to abstract over the different row types we use for the prompt display,
/// between the non-UDI and UDI cases.
enum RowBuilder {
    Wrap(Wrap),
    Flex(Flex),
}

impl RowBuilder {
    fn add_child(&mut self, child: Box<dyn Element>) {
        match self {
            RowBuilder::Wrap(w) => w.add_child(child),
            RowBuilder::Flex(f) => f.add_child(child),
        }
    }

    fn finish(self) -> Box<dyn Element> {
        match self {
            RowBuilder::Wrap(w) => w.finish(),
            RowBuilder::Flex(f) => f.finish(),
        }
    }
}

/// A view for displaying the prompt.
pub struct PromptDisplay {
    prompt: ModelHandle<CurrentPrompt>,
    display_chips: Vec<ViewHandle<DisplayChip>>,
    menu_positioning_provider: Arc<dyn MenuPositioningProvider>,
    session_context: Option<SessionContext>,
    model_events: ModelHandle<ModelEventDispatcher>,

    /// Whether the pane this prompt belongs to is currently focused.
    pane_is_focused: bool,
}

pub enum PromptDisplayEvent {
    OpenFile(String),
    ToggleMenu { open: bool },
    TryExecuteCommand(PromptChipShellCommand),
}

impl PromptDisplay {
    pub fn new(
        prompt: ModelHandle<CurrentPrompt>,
        menu_positioning_provider: Arc<dyn MenuPositioningProvider>,
        session_context: Option<SessionContext>,
        model_events: ModelHandle<ModelEventDispatcher>,
        ctx: &mut ViewContext<Self>,
    ) -> Self {
        ctx.observe(&prompt, |me, _, ctx| me.handle_prompt_change(ctx));

        Self {
            prompt,
            display_chips: vec![],
            menu_positioning_provider,
            session_context,
            model_events,
            pane_is_focused: true,
        }
    }

    pub fn has_open_chip_menu(&self, app: &AppContext) -> bool {
        self.display_chips
            .iter()
            .any(|chip| chip.as_ref(app).display_chip_kind().has_open_menu())
    }

    fn check_if_chip_values_have_changed(
        &mut self,
        new_chips: &[ChipResult],
        ctx: &mut ViewContext<Self>,
    ) -> bool {
        self.display_chips.len() != new_chips.len()
            || new_chips.iter().enumerate().any(|(i, chip_result)| {
                let existing_chip = &self.display_chips[i];
                existing_chip.read(ctx, |chip, _| {
                    chip.value() != chip_result.value.as_ref()
                        || chip.chip_kind() != &chip_result.kind
                })
            })
    }

    fn handle_prompt_change(&mut self, ctx: &mut ViewContext<Self>) {
        let new_chips = self.collect_chips(ctx);

        let should_update = self.check_if_chip_values_have_changed(&new_chips, ctx);

        if should_update {
            self.reset_chips(&new_chips, ctx);
        }
        ctx.notify();
    }

    /// Collects the current chips from the prompt model, filtering out chips with no value.
    fn collect_chips(&self, ctx: &AppContext) -> Vec<ChipResult> {
        PromptSnapshot::from_current_prompt(self.prompt.as_ref(ctx), ctx)
            .chips()
            .iter()
            .filter(|chip| chip.value.is_some())
            .cloned()
            .collect()
    }

    fn reset_chips(&mut self, new_chips: &[ChipResult], ctx: &mut ViewContext<Self>) {
        self.display_chips.clear();
        for chip_result in new_chips {
            let view_handle = ctx.add_typed_action_view(|ctx| {
                DisplayChip::new(
                    chip_result.clone(),
                    DisplayChipConfig {
                        menu_positioning_provider: self.menu_positioning_provider.clone(),
                        session_context: self.session_context.clone(),
                        model_events: self.model_events.clone(),
                    },
                    ctx,
                )
            });

            ctx.subscribe_to_view(&view_handle, move |_, _, event, ctx| match event {
                PromptDisplayChipEvent::OpenFile(value) => {
                    ctx.emit(PromptDisplayEvent::OpenFile(value.clone()));
                    ctx.notify();
                }
                PromptDisplayChipEvent::ToggleMenu { open } => {
                    ctx.emit(PromptDisplayEvent::ToggleMenu { open: *open });
                    ctx.notify();
                }
                PromptDisplayChipEvent::TryExecuteCommand(cmd) => {
                    ctx.emit(PromptDisplayEvent::TryExecuteCommand(cmd.clone()));
                    ctx.notify();
                }
            });

            self.display_chips.push(view_handle.clone());
        }
    }

    pub fn on_pane_focus_changed(&mut self, focused: bool, ctx: &mut ViewContext<Self>) {
        self.pane_is_focused = focused;
        let new_chips = self.collect_chips(ctx);
        if self.check_if_chip_values_have_changed(&new_chips, ctx) {
            self.reset_chips(&new_chips, ctx);
        }
        ctx.notify();
    }

    /// Update the session context and propagate it to all display chips
    pub fn update_session_context(
        &mut self,
        session_context: Option<SessionContext>,
        ctx: &mut ViewContext<Self>,
    ) {
        self.session_context = session_context.clone();

        // Update all existing display chips with the new session context
        for chip_view in &self.display_chips {
            chip_view.update(ctx, |chip, chip_ctx| {
                chip.update_session_context(session_context.clone(), chip_ctx);
            });
        }
    }

    /// The current prompt text.
    pub fn text(&self, ctx: &AppContext) -> String {
        self.prompt.as_ref(ctx).prompt_as_string(ctx)
    }

    pub fn close_all_chip_menus(&mut self, ctx: &mut ViewContext<Self>) {
        for chip_view in &self.display_chips {
            chip_view.update(ctx, |chip, chip_ctx| {
                chip.handle_action(&DisplayChipAction::CloseMenu, chip_ctx);
            });
        }
        ctx.notify();
    }
}

impl Entity for PromptDisplay {
    type Event = PromptDisplayEvent;
}

impl View for PromptDisplay {
    fn ui_name() -> &'static str {
        "PromptDisplay"
    }

    fn on_focus(&mut self, focus_ctx: &FocusContext, ctx: &mut ViewContext<Self>) {
        if focus_ctx.is_self_focused() {
            // Try to focus any open menu in the display chips
            for chip_view in &self.display_chips {
                let menu_focused =
                    chip_view.update(ctx, |chip, chip_ctx| chip.try_focus_open_menu(chip_ctx));
                if menu_focused {
                    return;
                }
            }
        }
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        let should_render_udi_chips =
            InputSettings::as_ref(app).is_universal_developer_input_enabled(app);
        let mut row = if should_render_udi_chips {
            RowBuilder::Wrap(
                Wrap::row()
                    .with_cross_axis_alignment(CrossAxisAlignment::Center)
                    .with_main_axis_alignment(MainAxisAlignment::Start)
                    .with_main_axis_size(MainAxisSize::Min)
                    .with_run_spacing(super::spacing::UDI_ROW_RUN_SPACING),
            )
        } else {
            RowBuilder::Flex(
                Flex::row()
                    .with_cross_axis_alignment(CrossAxisAlignment::Center)
                    .with_constrain_horizontal_bounds_to_parent(true)
                    .with_main_axis_size(MainAxisSize::Min),
            )
        };

        for display_chip in &self.display_chips {
            row.add_child(ChildView::new(display_chip).finish());
        }

        // This is a hack to apply horizontal clipping without vertical clipping (for padding).
        Container::new(
            Clipped::new(
                Container::new(row.finish())
                    .with_vertical_margin(4.)
                    .finish(),
            )
            .finish(),
        )
        .with_vertical_margin(-4.)
        .finish()
    }
}

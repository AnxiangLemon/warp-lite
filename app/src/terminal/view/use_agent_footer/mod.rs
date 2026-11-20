//! Footer bar for "Use agent" functionality during long-running commands.
//!
//! This module provides a footer that appears at the bottom of active long running blocks,
//! offering users the option to bring in the agent. For CLI agent commands (e.g., Claude Code,
//! Gemini CLI, Codex), it displays a specialized footer with additional functionality.

use crate::ai::blocklist::agent_view::agent_input_footer::{
    AgentInputFooter, AgentInputFooterEvent,
};
use crate::terminal::cli_agent_sessions::CLIAgentSessionsModel;
use crate::terminal::shared_session::SharedSessionScrollbackType;
mod warpify_footer;

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use parking_lot::FairMutex;
use pathfinder_color::ColorU;
use warp_core::settings::Setting;
use warp_core::ui::appearance::Appearance;
use warp_core::ui::color::contrast::{
    MinimumAllowedContrast, high_enough_contrast, pick_best_foreground_color,
};
use warp_core::ui::theme::Fill as ThemeFill;
use warp_core::ui::theme::color::internal_colors;
use warp_errors::report_error;
use warpify_footer::{WarpifyFooterView, WarpifyFooterViewEvent};
use warpui::elements::{
    ChildView, Container, CrossAxisAlignment, Empty, Expanded, Flex, MainAxisSize, ParentElement,
};
use warpui::keymap::Keystroke;
use warpui::{
    AppContext, Element, Entity, EntityId, ModelHandle, SingletonEntity, TypedActionView, View,
    ViewContext, ViewHandle,
};

use super::TerminalAction;
use crate::cmd_or_ctrl_shift;
use crate::settings::AISettings;
pub use crate::terminal::CLIAgent;
use crate::terminal::TerminalModel;
use crate::terminal::model_events::{ModelEvent, ModelEventDispatcher};
use crate::ui_components::blended_colors;
use crate::ui_components::icons::Icon;
use crate::view_components::action_button::{
    ActionButton, ActionButtonTheme, ButtonSize, KeystrokeSource, TooltipAlignment,
};

/// Small delay inserted between separate PTY writes to CLI agents.
/// (Used both for the mode-switch prefix split and for the `DelayedEnter`
/// submit strategy so each write is delivered as a distinct stdin read.)
const CLI_AGENT_PTY_WRITE_DELAY: Duration = Duration::from_millis(50);

/// Longer delay for agents (like Copilot) that need extra time after a
/// bracketed paste before they will accept a submit keystroke.
const CLI_AGENT_BRACKETED_PASTE_ENTER_DELAY: Duration = Duration::from_millis(300);

/// Longer delay between clipboard image pastes (Ctrl+V) to CLI agents.
/// The CLI agent needs time to read from the system clipboard before
/// we overwrite it with the next image.
const CLI_AGENT_IMAGE_PASTE_DELAY: Duration = Duration::from_millis(300);

/// ASCII prefixes that CLI agents use to switch input modes (e.g. `!` for bash
/// mode in Claude Code). When the rich input starts with one of these, the
/// prefix byte is written to the PTY separately so the agent can process it
/// before the rest of the command arrives.
#[allow(clippy::byte_char_slices)]
const CLI_AGENT_MODE_SWITCH_PREFIXES: &[u8] = &[b'!', b'&'];

/// Bytes that simulate a "paste image from clipboard" keystroke for the
/// foreground CLI agent. `0x16` is `Ctrl+V` (SYN); on Windows Claude Code
/// listens for `Alt+V` (`ESC` + `'v'`) instead. Mirrored from the equivalent
/// branch in `TerminalView::paste`.
fn cli_agent_paste_keystroke_bytes() -> Vec<u8> {
    if cfg!(windows) {
        vec![0x1b, b'v']
    } else {
        vec![0x16]
    }
}

/// How rich input delivers text + Enter to the CLI agent's PTY.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RichInputSubmitStrategy {
    /// Send text bytes followed by `\r` in a single write.
    /// Works for agents whose input layer processes the carriage return as
    /// a submit even when it arrives in the same buffer as the preceding text.
    Inline,
    /// Wrap text in bracketed paste escape sequences, then send `\r` separately.
    /// Required for agents like Codex whose paste-burst heuristics would
    /// otherwise suppress a rapid Enter after a character stream.
    BracketedPaste,
    /// Send text first, then `\r` after a short delay.
    /// For agents that don't respond to `\r` when it arrives in the same
    /// buffer as the text and don't support bracketed paste reliably.
    DelayedEnter,
    /// Wrap text in bracketed paste (reliable buffer insertion), then send
    /// `\r` after a delay. For agents like Copilot that need bracketed paste
    /// for reliable text delivery but also need a separate delayed Enter.
    BracketedPasteDelayedEnter,
}

/// Returns the strategy for submitting rich input text to a CLI agent's PTY.
fn rich_input_submit_strategy(agent: CLIAgent) -> RichInputSubmitStrategy {
    match agent {
        CLIAgent::Codex => RichInputSubmitStrategy::BracketedPaste,
        CLIAgent::OhMyPi => RichInputSubmitStrategy::BracketedPaste,
        CLIAgent::Copilot => RichInputSubmitStrategy::BracketedPasteDelayedEnter,
        CLIAgent::Claude
        | CLIAgent::OpenCode
        | CLIAgent::Gemini
        | CLIAgent::Auggie
        | CLIAgent::CursorCli => RichInputSubmitStrategy::DelayedEnter,
        CLIAgent::Hermes => RichInputSubmitStrategy::BracketedPaste,
        CLIAgent::Amp
        | CLIAgent::Droid
        | CLIAgent::Pi
        | CLIAgent::Goose
        | CLIAgent::Vibe
        | CLIAgent::Antigravity
        | CLIAgent::WarpTui
        | CLIAgent::Unknown => RichInputSubmitStrategy::Inline,
    }
}

static USE_AGENT_KEYSTROKE: LazyLock<Keystroke> =
    LazyLock::new(|| Keystroke::parse(cmd_or_ctrl_shift("enter")).expect("valid keystroke"));

/// Footer rendered at the bottom of the active long running block or alt screen element.
///
/// For regular commands, displays a 'Use agent' keystroke button to enter agent mode.
/// For CLI agent commands (e.g., Claude Code, Gemini CLI, Codex), displays a specialized
/// footer with image attachment, voice input, file explorer, view changes, and share buttons.
pub struct UseAgentToolbar {
    terminal_view_id: EntityId,
    terminal_model: Arc<FairMutex<TerminalModel>>,

    // Standard "Use agent" UI
    button: ViewHandle<ActionButton>,
    give_control_back_button: ViewHandle<ActionButton>,
    dismiss_button: ViewHandle<ActionButton>,
    dont_show_again_button: ViewHandle<ActionButton>,

    // Shared agent input footer (renders CLI agent mode when a CLI session is active).
    agent_input_footer: ViewHandle<AgentInputFooter>,

    // Warpify footer UI (shown when a subshell/SSH command is detected).
    warpify_footer_view: ViewHandle<WarpifyFooterView>,

    // `true` if the user has dismissed the footer.
    //
    // Footer dismissal is terminal pane-scoped, e.g. dismissal hides the footer for this
    // specific terminal pane for the lifetime of the pane.
    did_user_dismiss: bool,
}

impl UseAgentToolbar {
    pub(crate) fn new(
        terminal_view_id: EntityId,
        terminal_model: Arc<FairMutex<TerminalModel>>,
        model_event_dispatcher: &ModelHandle<ModelEventDispatcher>,
        agent_input_footer: ViewHandle<AgentInputFooter>,
        ctx: &mut ViewContext<Self>,
    ) -> Self {
        let button_size = ButtonSize::XSmall;

        let button = ctx.add_typed_action_view(|ctx| {
            ActionButton::new(
                "Use agent",
                AgentFooterButtonTheme::new(Some(terminal_model.clone())),
            )
            .with_icon(Icon::Agent)
            .with_keybinding(KeystrokeSource::Fixed(USE_AGENT_KEYSTROKE.clone()), ctx)
            .with_size(button_size)
            .with_tooltip("Ask the Warp agent to assist")
            .with_tooltip_alignment(TooltipAlignment::Left)
            .on_click(|ctx| {
                ctx.dispatch_typed_action(TerminalAction::SetInputModeAgent);
            })
        });
        let give_control_back_button = ctx.add_typed_action_view(|ctx| {
            ActionButton::new(
                "Give control back to agent",
                AgentFooterButtonTheme::new(Some(terminal_model.clone())),
            )
            .with_icon(Icon::Agent)
            .with_keybinding(KeystrokeSource::Fixed(USE_AGENT_KEYSTROKE.clone()), ctx)
            .with_size(button_size)
            .with_tooltip("Ask the Warp agent to resume")
            .with_tooltip_alignment(TooltipAlignment::Left)
            .on_click(|ctx| {
                ctx.dispatch_typed_action(TerminalAction::SetInputModeAgent);
            })
        });
        let dismiss_button = ctx.add_typed_action_view(|_| {
            ActionButton::new(
                "Dismiss",
                AgentFooterButtonTheme::new(Some(terminal_model.clone())),
            )
            .on_click(|ctx| {
                ctx.dispatch_typed_action(UseAgentToolbarAction::Dismiss { permanently: false });
            })
            .with_size(button_size)
        });
        let dont_show_again_button = ctx.add_typed_action_view(|_| {
            ActionButton::new(
                "Don't show again",
                AgentFooterButtonTheme::new(Some(terminal_model.clone())),
            )
            .on_click(|ctx| {
                ctx.dispatch_typed_action(UseAgentToolbarAction::Dismiss { permanently: true });
            })
            .with_size(button_size)
        });

        // Subscribe to agent input footer events to forward CLI-relevant ones.
        ctx.subscribe_to_view(&agent_input_footer, |me, _, event, ctx| {
            me.handle_agent_input_footer_event(event, ctx);
        });

        let warpify_footer_view =
            ctx.add_typed_action_view(|ctx| WarpifyFooterView::new(terminal_model.clone(), ctx));

        ctx.subscribe_to_view(&warpify_footer_view, |me, _, event, ctx| {
            me.handle_warpify_footer_event(event, ctx);
        });

        ctx.subscribe_to_model(model_event_dispatcher, |me, _, event, ctx| {
            if let ModelEvent::TerminalModeSwapped(..) = event {
                me.notify_and_notify_children(ctx);
            }
        });

        // Re-render when the CLI agent session state changes (e.g. status updates
        // from the plugin, session started/ended).
        let cli_agent_sessions = CLIAgentSessionsModel::handle(ctx);
        ctx.subscribe_to_model(&cli_agent_sessions, move |me, _, event, ctx| {
            if event.terminal_view_id() != terminal_view_id {
                return;
            }
            me.notify_and_notify_children(ctx);
        });

        Self {
            terminal_view_id,
            button,
            give_control_back_button,
            dismiss_button,
            dont_show_again_button,
            agent_input_footer,
            warpify_footer_view,
            terminal_model,
            did_user_dismiss: false,
        }
    }

    fn handle_agent_input_footer_event(
        &mut self,
        event: &AgentInputFooterEvent,
        ctx: &mut ViewContext<Self>,
    ) {
        // Forward CLI-relevant events from the shared agent input footer.
        match event {
            AgentInputFooterEvent::WriteToPty(text) => {
                ctx.emit(UseAgentToolbarEvent::WriteToPty(text.clone()));
            }
            AgentInputFooterEvent::InsertIntoCLIPty(text) => {
                ctx.emit(UseAgentToolbarEvent::InsertIntoCLIPty(text.clone()));
            }
            AgentInputFooterEvent::InsertIntoCLIRichInput(text) => {
                ctx.emit(UseAgentToolbarEvent::InsertIntoRichInput(text.clone()));
            }
            AgentInputFooterEvent::ToggleCodeReviewPane(agent) => {
                ctx.emit(UseAgentToolbarEvent::ToggleCodeReviewPane(*agent));
            }
            AgentInputFooterEvent::ToggleFileExplorer(agent) => {
                ctx.emit(UseAgentToolbarEvent::ToggleFileExplorer(*agent));
            }
            AgentInputFooterEvent::StartRemoteControl => {
                let scrollback_type = if self.cli_agent(ctx).is_some() {
                    SharedSessionScrollbackType::None
                } else {
                    SharedSessionScrollbackType::All
                };
                ctx.emit(UseAgentToolbarEvent::StartRemoteControl { scrollback_type });
            }
            AgentInputFooterEvent::StopRemoteControl => {
                ctx.emit(UseAgentToolbarEvent::StopRemoteControl);
            }
            AgentInputFooterEvent::OpenRichInput => {
                ctx.emit(UseAgentToolbarEvent::OpenRichInput);
            }
            AgentInputFooterEvent::HideRichInput => {
                ctx.emit(UseAgentToolbarEvent::HideRichInput);
            }
            // Non-CLI events are handled by Input's subscription, not here.
            _ => {}
        }
    }

    fn handle_warpify_footer_event(
        &mut self,
        event: &WarpifyFooterViewEvent,
        ctx: &mut ViewContext<Self>,
    ) {
        match event {
            WarpifyFooterViewEvent::Warpify => {
                ctx.emit(UseAgentToolbarEvent::Warpify);
            }
            WarpifyFooterViewEvent::UseAgent => {
                ctx.emit(UseAgentToolbarEvent::UseAgent);
            }
            WarpifyFooterViewEvent::Dismiss => {
                ctx.emit(UseAgentToolbarEvent::Dismiss);
            }
        }
    }

    pub(in crate::terminal) fn notify_and_notify_children(&mut self, ctx: &mut ViewContext<Self>) {
        ctx.notify();
        self.agent_input_footer.update(ctx, |_, ctx| ctx.notify());
        self.warpify_footer_view.update(ctx, |_, ctx| ctx.notify());
        self.button.update(ctx, |_, ctx| ctx.notify());
        self.give_control_back_button
            .update(ctx, |_, ctx| ctx.notify());
        self.dismiss_button.update(ctx, |_, ctx| ctx.notify());
        self.dont_show_again_button
            .update(ctx, |_, ctx| ctx.notify());
    }

    /// Returns whether the user has dismissed this footer.
    pub fn did_user_dismiss(&self) -> bool {
        self.did_user_dismiss
    }

    fn cli_agent(&self, app: &AppContext) -> Option<CLIAgent> {
        CLIAgentSessionsModel::as_ref(app)
            .session(self.terminal_view_id)
            .map(|session| session.agent)
    }

    /// Activates the warpify footer. When active, the footer shows the
    /// warpify view instead of the CLI agent or regular "Use agent" views.
    pub(in crate::terminal) fn show_warpify(&mut self, ctx: &mut ViewContext<Self>) {
        self.warpify_footer_view.update(ctx, |view, ctx| {
            view.show(ctx);
        });
        ctx.notify();
    }

    /// Deactivates the warpify footer so it reverts to its default behavior.
    pub(in crate::terminal) fn clear_warpify(&mut self, ctx: &mut ViewContext<Self>) {
        self.warpify_footer_view.update(ctx, |view, ctx| {
            view.clear(ctx);
        });
        ctx.notify();
    }

    /// Returns whether the warpify footer is currently active.
    pub(in crate::terminal) fn is_warpify_active(&self, app: &AppContext) -> bool {
        self.warpify_footer_view.as_ref(app).is_active()
    }
}

/// Events emitted by UseAgentToolbar.
pub enum UseAgentToolbarEvent {
    /// The footer was dismissed.
    Dismiss,
    /// Write text to the PTY (from CLI agent view).
    WriteToPty(String),
    /// Insert text into the CLI agent's PTY input using its paste strategy.
    InsertIntoCLIPty(String),
    /// Insert text into CLI agent rich input.
    InsertIntoRichInput(String),
    /// Toggle the code review pane (from CLI agent view).
    ToggleCodeReviewPane(CLIAgent),
    /// Toggle the file explorer (from CLI agent view).
    ToggleFileExplorer(CLIAgent),
    /// Start remote control (one-click share without modal).
    StartRemoteControl {
        scrollback_type: SharedSessionScrollbackType,
    },
    /// Stop remote control (stop the active shared session).
    StopRemoteControl,
    /// Open the rich input editor for composing a prompt.
    OpenRichInput,
    /// Hide the rich input editor (same as Escape).
    HideRichInput,
    /// User chose to warpify the subshell.
    Warpify,
    /// User chose to use the agent.
    UseAgent,
}

impl Entity for UseAgentToolbar {
    type Event = UseAgentToolbarEvent;
}

impl View for UseAgentToolbar {
    fn ui_name() -> &'static str {
        "UseAgentToolbar"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        // If the warpify footer is active, delegate rendering to the warpify footer view.
        if self.warpify_footer_view.as_ref(app).is_active() {
            return ChildView::new(&self.warpify_footer_view).finish();
        }

        // Hide the toolbar entirely when CLI rich input is open,
        // since the Input view renders its own footer in that state.
        if CLIAgentSessionsModel::as_ref(app).is_input_open(self.terminal_view_id) {
            return Empty::new().finish();
        }

        // If a CLI agent is detected, delegate rendering to the CLI agent footer view.
        // Wrap with horizontal padding matching the terminal view padding so the footer
        // aligns consistently with the input context (which inherits terminal padding).
        if let Some(cli_agent) = self.cli_agent(app) {
            if !cli_agent.supports_cli_agent_footer() {
                return Empty::new().finish();
            }
            let mut container = Container::new(ChildView::new(&self.agent_input_footer).finish())
                .with_horizontal_padding(*super::PADDING_LEFT);

            // Apply the alt screen background on this outer container so it covers
            // the horizontal padding area as well, preventing a visible color mismatch
            // between the padding and the footer content.
            let terminal_model = self.terminal_model.lock();
            if terminal_model.is_alt_screen_active()
                && let Some(bg_color) = terminal_model.alt_screen().inferred_bg_color()
            {
                container = container.with_background(bg_color);
            }

            return container.finish();
        }

        let terminal_model = self.terminal_model.lock();

        let active_block = terminal_model.block_list().active_block();
        let show_give_control_back_button = active_block.is_eligible_for_agent_handoff();
        let show_dismiss_actions = active_block.requested_command_action_id().is_none();

        let mut button_row = Flex::row()
            .with_spacing(4.)
            .with_main_axis_size(MainAxisSize::Max)
            .with_cross_axis_alignment(CrossAxisAlignment::Center)
            .with_child(
                ChildView::new(if show_give_control_back_button {
                    &self.give_control_back_button
                } else {
                    &self.button
                })
                .finish(),
            );

        if show_dismiss_actions {
            button_row = button_row
                .with_child(Expanded::new(1., Empty::new().finish()).finish())
                .with_child(ChildView::new(&self.dismiss_button).finish());

            if !show_give_control_back_button {
                button_row =
                    button_row.with_child(ChildView::new(&self.dont_show_again_button).finish());
            }
        }

        let mut container = Container::new(button_row.finish())
            .with_horizontal_padding(*super::PADDING_LEFT)
            .with_vertical_padding(4.);

        if terminal_model.is_alt_screen_active()
            && let Some(bg_color) = terminal_model.alt_screen().inferred_bg_color()
        {
            container = container.with_background(bg_color);
        }

        container.finish()
    }
}

#[derive(Debug, Clone)]
pub enum UseAgentToolbarAction {
    Dismiss { permanently: bool },
}

impl TypedActionView for UseAgentToolbar {
    type Action = UseAgentToolbarAction;

    fn handle_action(&mut self, action: &Self::Action, ctx: &mut ViewContext<Self>) {
        let UseAgentToolbarAction::Dismiss { permanently } = action;
        self.did_user_dismiss = true;
        ctx.emit(UseAgentToolbarEvent::Dismiss);

        if *permanently {
            AISettings::handle(ctx).update(ctx, |settings, ctx| {
                if let Err(e) = settings
                    .should_render_use_agent_footer_for_user_commands
                    .set_value(false, ctx)
                {
                    report_error!(
                        e.context("Failed to set `ShouldRenderUseAgentToolbarForUserCommands`")
                    );
                }
            });
        }

        ctx.notify();
    }
}

#[derive(Clone)]
pub(super) struct AgentFooterButtonTheme {
    /// When set, enables alt-screen contrast adjustment for text and border.
    terminal_model: Option<Arc<FairMutex<TerminalModel>>>,
}

impl AgentFooterButtonTheme {
    pub fn new(terminal_model: Option<Arc<FairMutex<TerminalModel>>>) -> Self {
        Self { terminal_model }
    }

    /// Returns the inferred background colour of the alt screen, if active.
    fn inferred_alt_screen_bg(&self) -> Option<ColorU> {
        let terminal_model = self.terminal_model.as_ref()?;
        let terminal_model = terminal_model.lock();
        terminal_model
            .is_alt_screen_active()
            .then(|| terminal_model.alt_screen().inferred_bg_color())
            .flatten()
    }

    /// Picks a colour that contrasts well against `bg`, choosing between two
    /// neutral candidates.
    fn contrast_adjusted_color(
        bg: ColorU,
        default: ColorU,
        contrast: MinimumAllowedContrast,
        appearance: &Appearance,
    ) -> ColorU {
        if high_enough_contrast(default, bg, contrast) {
            default
        } else {
            pick_best_foreground_color(
                bg,
                blended_colors::neutral_2(appearance.theme()),
                blended_colors::neutral_6(appearance.theme()),
                contrast,
            )
        }
    }
}

impl ActionButtonTheme for AgentFooterButtonTheme {
    fn background(&self, hovered: bool, appearance: &Appearance) -> Option<ThemeFill> {
        if hovered {
            Some(internal_colors::fg_overlay_2(appearance.theme()))
        } else {
            None
        }
    }

    fn border(&self, appearance: &Appearance) -> Option<ColorU> {
        let color = appearance.theme().outline().into_solid();
        if let Some(bg) = self.inferred_alt_screen_bg() {
            return Some(Self::contrast_adjusted_color(
                bg,
                color,
                MinimumAllowedContrast::NonText,
                appearance,
            ));
        }
        Some(color)
    }

    fn text_color(
        &self,
        _hovered: bool,
        _background: Option<ThemeFill>,
        appearance: &Appearance,
    ) -> ColorU {
        let color = appearance
            .theme()
            .sub_text_color(appearance.theme().surface_1())
            .into_solid();

        // If rendered in the alt screen, the footer is rendered with the inferred background color
        // of the alt screen output grid (if there is one). In such cases, we have to ensure that
        // the text within the footer is high-contrast enough to be legible, since the background
        // color can essentially be anything.
        if let Some(bg) = self.inferred_alt_screen_bg() {
            return Self::contrast_adjusted_color(
                bg,
                color,
                MinimumAllowedContrast::Text,
                appearance,
            );
        }
        color
    }
}

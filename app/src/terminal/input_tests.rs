use std::collections::HashSet;
use std::sync::Arc;

use chrono::Local;
use fuzzy_match::FuzzyMatchResult;
use smol_str::SmolStr;
use unindent::Unindent;
use warp_completer::completer::{
    EngineFileType, Match, MatchStrategy, MatchedSuggestion, PathSeparators, Priority, Suggestion,
    SuggestionResults, SuggestionType,
};
use warp_completer::meta::Span;
use warp_util::user_input::UserInput;
use warpui::platform::WindowStyle;
use warpui::text::SelectionType;
use warpui::{App, UpdateView, WindowId};

use super::*;
use crate::editor::{DisplayPoint, EditorAction, Point};
use crate::input_suggestions::Item;
use crate::settings::import::model::ImportedConfigModel;
use crate::settings::{AliasExpansionSettings, AppEditorSettings};
use crate::terminal::TerminalView;
use crate::terminal::block_list_viewport::ScrollPosition;
use crate::terminal::event::{BlockMetadataReceivedEvent, BootstrappedEvent};
use crate::terminal::local_shell::LocalShellState;
use crate::terminal::local_tty::shell::ShellStarter;
use crate::terminal::model::ansi::{Handler, PromptMetadata};
use crate::terminal::model::blocks::{BlockListPoint, insert_block};
use crate::terminal::model::grid::Dimensions as _;
use crate::terminal::model::index::Side;
use crate::terminal::model::session::command_executor::NoOpCommandExecutor;
use crate::terminal::model::session::{BootstrapSessionType, SessionInfo};
use crate::terminal::model::terminal_model::BlockIndex;
use crate::terminal::model_events::ModelEvent;
use crate::terminal::shell::ShellType;
use crate::terminal::writeable_pty::command_history::update_command_history;
use crate::workspace::ToastStack;

#[test]
fn renders_git_checkout_prompt_chip_command_as_single_shell_argument() {
    let command = PromptChipShellCommand::GitCheckout {
        branch_name: "poc;id>/tmp/proof $(whoami) `id` | cat 'tail'".to_string(),
    };

    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::Bash),
        r#"git checkout 'poc;id>/tmp/proof $(whoami) `id` | cat '"'"'tail'"'"''"#
    );
    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::Zsh),
        r#"git checkout 'poc;id>/tmp/proof $(whoami) `id` | cat '"'"'tail'"'"''"#
    );
    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::Fish),
        r"git checkout 'poc;id>/tmp/proof $(whoami) `id` | cat \'tail\''"
    );
    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::PowerShell),
        "git checkout 'poc;id>/tmp/proof $(whoami) `id` | cat ''tail'''"
    );
}

#[test]
fn renders_nvm_use_prompt_chip_command_as_single_shell_argument() {
    let command = PromptChipShellCommand::NvmUse {
        version: "v20.0.0;touch /tmp/pwn 'x'".to_string(),
    };

    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::Bash),
        r#"nvm use 'v20.0.0;touch /tmp/pwn '"'"'x'"'"''"#
    );
    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::Fish),
        r"nvm use 'v20.0.0;touch /tmp/pwn \'x\''"
    );
    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::PowerShell),
        "nvm use 'v20.0.0;touch /tmp/pwn ''x'''"
    );
}

#[test]
fn renders_change_directory_prompt_chip_command_as_single_shell_argument() {
    let command = PromptChipShellCommand::ChangeDirectory {
        dir_name: "repo dir;rm -rf / 'x'".to_string(),
    };

    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::Bash),
        r#"cd 'repo dir;rm -rf / '"'"'x'"'"''"#
    );
    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::PowerShell),
        "cd 'repo dir;rm -rf / ''x'''"
    );
}

#[test]
fn renders_echo_prompt_chip_command_as_single_shell_argument() {
    let command = PromptChipShellCommand::Echo {
        message: "a message containing \"double\" and 'single' quotes",
    };

    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::Bash),
        r#"echo 'a message containing "double" and '"'"'single'"'"' quotes'"#
    );
    assert_eq!(
        render_prompt_chip_shell_command(&command, ShellType::PowerShell),
        r#"echo 'a message containing "double" and ''single'' quotes'"#
    );
}

#[test]
fn renders_fixed_prompt_chip_command_without_interpolation() {
    assert_eq!(
        render_prompt_chip_shell_command(
            &PromptChipShellCommand::NvmInstallLatestNode,
            ShellType::Bash,
        ),
        "nvm install node"
    );
}

fn bootstrap_terminal(
    terminal: &ViewHandle<TerminalView>,
    bootstrapped_event: BootstrappedEvent,
    app: &mut App,
) {
    let session_id = bootstrapped_event.session_info.session_id;
    terminal.update(app, |terminal, ctx| {
        terminal.model.lock().block_list_mut().set_bootstrapped();

        // Set session_id since precmd is not called in unit tests.
        terminal
            .model
            .lock()
            .block_list_mut()
            .active_block_for_test()
            .set_session_id(session_id);
        let model_event_dispatcher = terminal.model_event_dispatcher().clone();
        model_event_dispatcher.update(ctx, |dispatcher, _| {
            dispatcher.set_active_session_id(session_id);
        });

        History::handle(ctx).update(ctx, |history, ctx| {
            let session = Arc::new(Session::new(
                bootstrapped_event.session_info.as_ref().clone(),
                Arc::new(NoOpCommandExecutor::default()),
            ));
            // Keep the fixture's history independent of the host shell history file.
            history.init_session_with(session, async { Vec::new() }, ctx);
        });

        terminal.sessions_model().update(ctx, |sessions, ctx| {
            let BootstrappedEvent {
                session_info,
                restored_block_commands,
                rcfiles_duration_seconds,
                spawning_command,
            } = bootstrapped_event;
            sessions.initialize_bootstrapped_session(
                *session_info,
                spawning_command,
                restored_block_commands,
                rcfiles_duration_seconds,
                ctx,
            );
        });
    });
}

fn enable_vim_mode(app: &mut App) {
    AppEditorSettings::handle(app).update(app, |editor_settings, ctx| {
        editor_settings
            .vim_mode
            .set_value(true, ctx)
            .expect("set value must succeed");
    });
}

pub async fn add_window_with_bootstrapped_terminal(
    app: &mut App,
    history_file_commands: Option<Vec<String>>,
    session_info: Option<SessionInfo>,
) -> ViewHandle<TerminalView> {
    add_window_with_bootstrapped_terminal_and_window_id(app, history_file_commands, session_info)
        .await
        .1
}

pub async fn add_window_with_bootstrapped_terminal_and_window_id(
    app: &mut App,
    history_file_commands: Option<Vec<String>>,
    session_info: Option<SessionInfo>,
) -> (WindowId, ViewHandle<TerminalView>) {
    let tips_model = app.add_model(|_| TipsCompleted::default());

    let shell_starter_source = ShellStarter::init(Default::default())
        .expect("Could not create a shell starter source or wsl name")
        .to_shell_starter_source()
        .await
        .expect("Could not create a shell starter source");
    let shell_type = shell_starter_source.shell_type();

    let session_info = session_info
        .unwrap_or_else(SessionInfo::new_for_test)
        .with_session_type(BootstrapSessionType::Local)
        .with_shell_type(shell_type);
    let history_file_commands = history_file_commands.unwrap_or_default();

    let (window_id, terminal) = app.add_window(WindowStyle::NotStealFocus, move |ctx| {
        TerminalView::new_for_test(tips_model, None, ctx)
    });

    // TODO(vorporeal): There's a lot of fuckiness here.  `TerminalView::new_for_test`
    // calls `TerminalModel::new_for_test`, which fakes the InitShell and Bootstrapped
    // lifecycle events.  We then _also_ bootstrap the terminal here, which can and does
    // lead to inconsistent states.  We ought to only bootstrap the terminal once.
    let session_id = session_info.session_id;
    let bootstrapped_event = BootstrappedEvent {
        session_info: Box::new(session_info),
        restored_block_commands: history_file_commands
            .into_iter()
            .map(|command| HistoryEntry::command_at_time(command, Local::now(), None, true))
            .collect_vec(),
        rcfiles_duration_seconds: None,
        spawning_command: "test command".to_string(),
    };
    bootstrap_terminal(&terminal, bootstrapped_event, app);

    // Wait until history has been initialized for the session.
    let mut history_handle = History::handle(app);
    History::initialized_sessions(&mut history_handle, app, vec![session_id]).await;

    let input = terminal.read(app, |terminal, _| terminal.input().clone());
    // Notify the input that the session has bootstrapped
    input.update(app, |input, ctx| {
        input.set_active_block_metadata(BlockMetadata::new(Some(session_id), None), false, ctx);
    });
    (window_id, terminal)
}

/// Simulates being in a particular directory, for the purposes of completion
/// and syntax highlighting. The current directory is used to resolve
/// paths when parsing commands, and without it, completion/highlighting will
/// not run.
///
/// In particular, this sends precmd data and sets the active block's metadata.
pub fn simulate_directory_for_completion<A, S>(
    session_id: SessionId,
    terminal: &ViewHandle<TerminalView>,
    app: &mut A,
    directory: S,
) where
    A: UpdateView,
    S: Into<String>,
{
    let directory = directory.into();
    terminal.update(app, |terminal, ctx| {
        let block_metadata = BlockMetadata::new(Some(session_id), Some(directory.clone()));
        let block_index = {
            let mut model = terminal.model.lock();
            model.block_list_mut().prompt_only_precmd(PromptMetadata {
                pwd: Some(directory.clone()),
                session_id: Some(session_id.into()),
                ..Default::default()
            });
            model.block_list().active_block_index()
        };

        // Normally, the precmd message should be sufficient to also set this block metadata.
        // However, in unit tests the foreground executor does not relay the event, so notify
        // the dispatcher directly for models that observe active-session metadata.
        terminal
            .model_event_dispatcher()
            .update(ctx, |dispatcher, ctx| {
                dispatcher.set_active_session_id(session_id);
                ctx.emit(ModelEvent::BlockMetadataReceived(
                    BlockMetadataReceivedEvent {
                        block_metadata: block_metadata.clone(),
                        block_index,
                        is_after_in_band_command: false,
                        is_done_bootstrapping: true,
                    },
                ));
            });

        // Keep the input's block metadata in sync with the active-session metadata above.
        terminal.input().update(ctx, |input, ctx| {
            input.set_active_block_metadata(block_metadata, false, ctx);
        });
    });
}

fn argument_suggestion(name: impl Into<SmolStr>) -> MatchedSuggestion {
    let suggestion = Suggestion::with_same_display_and_replacement(
        name,
        None,
        SuggestionType::Argument,
        Priority::default(),
    );
    MatchedSuggestion::new(
        suggestion,
        Match::Prefix {
            is_case_sensitive: true,
        },
    )
}

/// Creates a [`MatchedSuggestion`] for a file completion result.
/// Specifically, we ensure the replacement is the entire path
/// while the display text is just the string after the last valid path separator.
fn file_suggestion(path: impl Into<SmolStr>) -> MatchedSuggestion {
    let replacement = path.into();
    let display = replacement
        .rsplit(PathSeparators::for_os().all)
        .next()
        .map(Into::into)
        .unwrap_or_else(|| replacement.clone());

    let suggestion = Suggestion::new(
        display,
        replacement,
        None,
        SuggestionType::Argument,
        Priority::default(),
    )
    .with_file_type(EngineFileType::File);

    MatchedSuggestion::new(
        suggestion,
        Match::Prefix {
            is_case_sensitive: true,
        },
    )
}

fn case_insensitive_argument_suggestion(name: impl Into<SmolStr>) -> MatchedSuggestion {
    let suggestion = Suggestion::with_same_display_and_replacement(
        name,
        None,
        SuggestionType::Argument,
        Priority::default(),
    );
    MatchedSuggestion::new(
        suggestion,
        Match::Prefix {
            is_case_sensitive: false,
        },
    )
}

fn case_insensitive_exact_argument_suggestion(name: impl Into<SmolStr>) -> MatchedSuggestion {
    let suggestion = Suggestion::with_same_display_and_replacement(
        name,
        None,
        SuggestionType::Argument,
        Priority::default(),
    );
    MatchedSuggestion::new(
        suggestion,
        Match::Exact {
            is_case_sensitive: false,
        },
    )
}

fn fuzzy_argument_suggestion(
    name: impl Into<SmolStr>,
    matched_indices: Vec<usize>,
) -> MatchedSuggestion {
    let suggestion = Suggestion::with_same_display_and_replacement(
        name,
        None,
        SuggestionType::Argument,
        Priority::default(),
    );
    MatchedSuggestion::new(
        suggestion,
        Match::Fuzzy {
            match_result: FuzzyMatchResult {
                score: 1,
                matched_indices,
            },
        },
    )
}

fn editor_model_snapshot(input: &Input, ctx: &mut ViewContext<Input>) -> EditorSnapshot {
    input
        .editor()
        .read(ctx, |editor, ctx| editor.snapshot_model(ctx))
}

fn set_alias_expansion_setting(new_value: bool, app: &mut App) {
    AliasExpansionSettings::handle(app).update(app, |settings, ctx| {
        if let Err(e) = settings.alias_expansion_enabled.set_value(new_value, ctx) {
            panic!("Unable to set alias expansion setting in test, {e:?}");
        }
    });
}

/// Inserts block with dummy text and returns the block index.
fn insert_dummy_block(terminal: ViewHandle<TerminalView>, app: &mut App) -> BlockIndex {
    terminal.update(app, |terminal_view, _ctx| {
        let mut terminal_model = terminal_view.model.lock();
        let blocks = terminal_model.block_list_mut();
        // Add two lines to the command grid and output grid in a new block.
        insert_block(blocks, "cmd_a\ncmd_b\n", "output_a\noutput_b\n")
    })
}

/// Selects the first line in the command grid of given block.
fn select_first_command_line_of_block(
    block_index: BlockIndex,
    terminal: ViewHandle<TerminalView>,
    app: &mut App,
) {
    terminal.update(app, |terminal_view, _ctx| {
        let mut terminal_model = terminal_view.model.lock();
        let blocks = terminal_model.block_list_mut();
        let block = blocks.block_at(block_index).expect("block should exist");
        // Selections are inclusive of endpoint, hence we need to identify the last column to select the first command.
        let block_command_columns = block.prompt_and_command_grid().grid_handler().columns();
        let command_grid_offset = block.command_grid_offset();
        // Create a selection that just spans the first line of the command grid in the block.
        blocks.start_selection(
            BlockListPoint::new(command_grid_offset, 0),
            SelectionType::Simple,
            Side::Left,
        );
        blocks.update_selection(
            BlockListPoint::new(command_grid_offset, block_command_columns),
            Side::Right,
        );
        let selection = blocks.selection();
        assert!(selection.is_some());
    });
}

fn build_suggestion_results<S: Into<Span>>(
    suggestions: Vec<MatchedSuggestion>,
    replacement_span: S,
    matcher: MatchStrategy,
) -> Option<SuggestionResults> {
    Some(SuggestionResults {
        replacement_span: replacement_span.into(),
        suggestions,
        match_strategy: matcher,
    })
}

#[test]
fn test_should_show_completions_in_ai_input() {
    // Test cases where the function should return true
    // i.e. we should trigger completions-as-you-type in AI input.
    assert!(should_show_completions_in_ai_input("/"));
    assert!(should_show_completions_in_ai_input("/foo"));
    assert!(should_show_completions_in_ai_input("some text /foo"));

    assert!(should_show_completions_in_ai_input("./"));
    assert!(should_show_completions_in_ai_input("./foo"));
    assert!(should_show_completions_in_ai_input("some text ./foo"));

    assert!(should_show_completions_in_ai_input("foo/"));
    assert!(should_show_completions_in_ai_input("~/"));
    assert!(should_show_completions_in_ai_input("foo/bar"));
    assert!(should_show_completions_in_ai_input("some text foo/bar"));

    assert!(should_show_completions_in_ai_input("../"));
    assert!(should_show_completions_in_ai_input("../foo"));
    assert!(should_show_completions_in_ai_input("bar ../foo"));

    // Test cases where the function should return false
    // i.e. we should NOT trigger completions-as-you-type in AI input.
    assert!(!should_show_completions_in_ai_input("foo"));
    assert!(!should_show_completions_in_ai_input("some text/ foo"));
    assert!(!should_show_completions_in_ai_input("./bar foo"));
    assert!(!should_show_completions_in_ai_input("some text / bar foo"));
    assert!(!should_show_completions_in_ai_input(""));
    assert!(!should_show_completions_in_ai_input("../foo bar"));
    // Space at the end invalidates triggering completions.
    assert!(!should_show_completions_in_ai_input("../foo "));
}

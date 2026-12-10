use itertools::Itertools;
use warpui::modals::{AlertDialogWithCallbacks, AppModalCallback, ModalButton};
use warpui::{AppContext, WeakViewHandle, WindowId};

use crate::pane_group::PaneGroup;
use crate::session_management::{RunningSessionSummary, SessionNavigationData};
use crate::workspace::Workspace;

/// Scope of what's being quit/closed.
#[derive(Clone)]
enum QuitScope {
    Tabs(Vec<WeakViewHandle<PaneGroup>>),
    Window(WindowId),
    App,
}

/// Summary of unsaved data and running processes to show the user before they quit.
pub struct UnsavedStateSummary {
    scope: QuitScope,

    /// Total number of long-running commands.
    pub total_long_running_commands: usize,

    /// All terminal sessions in this scope.
    terminal_sessions: Vec<SessionNavigationData>,
}

/// Builder for a warning dialog that displays unsaved state.
pub struct QuitWarningDialog<'a> {
    state: &'a UnsavedStateSummary,

    on_confirm: Option<AppModalCallback>,
    on_cancel: Option<AppModalCallback>,
    on_show_processes: Option<AppModalCallback>,
}

impl QuitScope {
    /// All sessions in this scope.
    fn sessions(&self, ctx: &AppContext) -> Vec<SessionNavigationData> {
        match self {
            Self::Tabs(tabs) => {
                // We can't use SessionNavigationData::all_sessions here, as the caller is likely
                // updating the tab's Workspace. This temporarily removes it from the app context,
                // so it's not visible to all_sessions.
                tabs.iter()
                    .filter_map(|tab| tab.upgrade(ctx))
                    .flat_map(|pane_group| {
                        pane_group.as_ref(ctx).pane_sessions(
                            pane_group.id(),
                            pane_group.window_id(ctx),
                            ctx,
                        )
                    })
                    .collect_vec()
            }
            Self::Window(window_id) => SessionNavigationData::all_sessions(ctx)
                .filter(|session| session.window_id() == *window_id)
                .collect_vec(),
            Self::App => SessionNavigationData::all_sessions(ctx).collect_vec(),
        }
    }
}

impl UnsavedStateSummary {
    pub fn for_app(ctx: &mut AppContext) -> Self {
        Self::for_scope(QuitScope::App, ctx)
    }

    pub fn for_window(window_id: WindowId, ctx: &mut AppContext) -> Self {
        Self::for_scope(QuitScope::Window(window_id), ctx)
    }

    pub fn for_tabs(tabs: Vec<WeakViewHandle<PaneGroup>>, ctx: &mut AppContext) -> Self {
        Self::for_scope(QuitScope::Tabs(tabs), ctx)
    }
}

impl UnsavedStateSummary {
    fn for_scope(scope: QuitScope, ctx: &mut AppContext) -> Self {
        let sessions = scope.sessions(ctx);
        let sessions_summary = RunningSessionSummary::new(&sessions);

        UnsavedStateSummary {
            scope,
            total_long_running_commands: sessions_summary.long_running_cmds.len(),
            terminal_sessions: sessions,
        }
    }

    pub fn should_display_warning(&self) -> bool {
        matches!(self.scope, QuitScope::App | QuitScope::Window(_))
    }

    pub fn running_sessions(&self) -> RunningSessionSummary<'_> {
        RunningSessionSummary::new(&self.terminal_sessions)
    }

    /// Initializes a [`QuitWarningDialog`] with this summary of unsaved state.
    pub fn dialog(&self) -> QuitWarningDialog<'_> {
        QuitWarningDialog::new(self)
    }

    /// Builds warning text describing what unsaved data there is.
    pub fn warning_text(&self) -> String {
        let scope = match self.scope {
            QuitScope::Tabs(ref tabs) if tabs.len() == 1 => "当前标签页",
            QuitScope::Window(_) => "当前窗口",
            QuitScope::App | QuitScope::Tabs(_) => "这些会话",
        };
        let mut lines = Vec::new();
        if self.total_long_running_commands > 0 {
            lines.push(format!(
                "{scope}中有 {} 个进程仍在运行，关闭后这些进程会结束。",
                self.total_long_running_commands
            ));
        }
        if lines.is_empty() {
            lines.push(match self.scope {
                QuitScope::App => "退出后会结束所有终端会话。".to_owned(),
                QuitScope::Window(_) => "关闭后会结束此窗口中的终端会话。".to_owned(),
                QuitScope::Tabs(_) => "关闭后会结束所选标签页中的终端会话。".to_owned(),
            });
        }
        lines.join("\n")
    }
}

impl<'a> QuitWarningDialog<'a> {
    pub fn new(state: &'a UnsavedStateSummary) -> Self {
        Self {
            state,
            on_confirm: None,
            on_cancel: None,
            on_show_processes: None,
        }
    }

    /// Set the callback to invoke if the user cancels quitting.
    pub fn on_cancel<F: FnOnce(&mut AppContext) + 'static>(mut self, f: F) -> Self {
        self.on_cancel = Some(Box::new(f));
        self
    }

    /// Set the callback to invoke if the user confirms quitting with unsaved state.
    pub fn on_confirm<F: FnOnce(&mut AppContext) + 'static>(mut self, f: F) -> Self {
        self.on_confirm = Some(Box::new(f));
        self
    }

    /// Set the callback to invoke if the user requests to see running processes.
    pub fn on_show_processes<F: FnOnce(&mut AppContext) + 'static>(mut self, f: F) -> Self {
        self.on_show_processes = Some(Box::new(f));
        self
    }

    pub fn build(self) -> AlertDialogWithCallbacks<AppModalCallback> {
        let QuitWarningDialog {
            state,
            on_confirm,
            on_cancel,
            on_show_processes,
        } = self;

        let mut buttons = Vec::new();

        if let Some(callback) = on_confirm {
            let confirm_title = match state.scope {
                QuitScope::App => "确认退出",
                _ => "",
            };
            buttons.push(ModalButton::for_app(confirm_title.to_string(), callback));
        }

        if let Some(callback) = on_show_processes
            && state.total_long_running_commands > 0
        {
            buttons.push(ModalButton::for_app(
                "查看进程".to_string(),
                move |app| {
                    callback(app);
                },
            ))
        }

        if let Some(callback) = on_cancel {
            buttons.push(ModalButton::for_app("取消".to_string(), callback));
        }

        let title = match &state.scope {
            QuitScope::Tabs(tabs) if tabs.len() == 1 => "关闭标签页？",
            QuitScope::Tabs(_) => "关闭这些标签页？",
            QuitScope::Window(_) => "关闭窗口？",
            QuitScope::App => "退出 Warp Lite？",
        };

        AlertDialogWithCallbacks::for_app(title, state.warning_text(), buttons, |_| {})
    }

    /// Show the quit warning dialog. This returns `true` if the dialog was shown, and `false` if
    /// the current platform doesn't support showing a modal.
    pub fn show(self, ctx: &mut AppContext) -> bool {
        let session_summary = self.state.running_sessions();
        let dialog = self.build();
        // We don't support showing a modal on all platforms.
        let mut shown = false;
        if cfg!(target_os = "macos") {
            ctx.show_native_platform_modal(dialog);
            shown = true;
        } else if cfg!(any(target_os = "linux", target_os = "freebsd", windows)) {
            // Find a window to show the Warp-native modal in. If there is no active window, use
            // one of the windows with a running process.
            let window_id_to_focus = ctx
                .windows()
                .active_window()
                .or_else(|| session_summary.windows_running().iter().next().copied())
                .or_else(|| ctx.window_ids().next());
            if let Some(window_id_to_focus) = window_id_to_focus {
                ctx.windows().show_window_and_focus_app(window_id_to_focus);
                if let Some(workspace) = ctx
                    .views_of_type::<Workspace>(window_id_to_focus)
                    .and_then(|workspaces| workspaces.first().cloned())
                {
                    workspace.update(ctx, |view, ctx| {
                        view.show_native_modal(dialog, ctx);
                    });
                    shown = true;
                }
            }
        }
        shown
    }
}

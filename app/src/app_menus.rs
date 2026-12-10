use warpui::actions::StandardAction;
use warpui::keymap::{Keystroke, Trigger};
use warpui::platform::menu::{
    CustomMenuItem, Menu, MenuBar, MenuItem, MenuItemProperties, MenuItemPropertyChanges,
};
use warpui::windowing::WindowManager;
use warpui::{AppContext, SingletonEntity};

use crate::util::bindings::{self, CustomAction, trigger_to_keystroke};

type CheckmarkStatusGetter = dyn Fn(&mut AppContext) -> bool + 'static;

pub fn menu_bar(ctx: &mut AppContext) -> MenuBar {
    let local_menu = |name, actions: &[CustomAction]| {
        Menu::new(
            name,
            actions
                .iter()
                .map(|action| updateable_custom_item_without_checkmark(*action, ctx))
                .collect(),
        )
    };
    let app_menu = Menu::new(
        "Warp Lite",
        vec![
            updateable_custom_item_without_checkmark(CustomAction::ShowAboutWarp, ctx),
            updateable_custom_item_without_checkmark(CustomAction::ShowSettings, ctx),
            MenuItem::Separator,
            MenuItem::Services,
            MenuItem::Standard(StandardAction::Hide),
            MenuItem::Standard(StandardAction::HideOtherApps),
            MenuItem::Standard(StandardAction::ShowAllApps),
            MenuItem::Separator,
            MenuItem::Standard(StandardAction::Quit),
        ],
    );
    let file_menu = Menu::new(
        "文件",
        vec![
            MenuItem::Custom(CustomMenuItem::new(
                "新建窗口",
                open_new_window,
                no_updates,
                Some(Keystroke::parse("cmd-n").expect("Valid keystroke")),
            )),
            MenuItem::Custom(CustomMenuItem::new(
                "新建终端标签页",
                open_new_default_tab_or_window,
                no_updates,
                Some(Keystroke::parse("cmd-t").expect("Valid keystroke")),
            )),
            updateable_custom_item_without_checkmark(CustomAction::ReopenClosedSession, ctx),
            MenuItem::Separator,
            updateable_custom_item_without_checkmark(CustomAction::CloseCurrentSession, ctx),
            updateable_custom_item_without_checkmark(CustomAction::CloseWindow, ctx),
        ],
    );
    MenuBar::new(vec![
        app_menu,
        file_menu,
        local_menu(
            "编辑",
            &[
                CustomAction::Undo,
                CustomAction::Redo,
                CustomAction::Cut,
                CustomAction::Copy,
                CustomAction::Paste,
                CustomAction::SelectAll,
                CustomAction::ClearEditor,
                CustomAction::Find,
                CustomAction::FocusInput,
            ],
        ),
        local_menu(
            "视图",
            &[
                CustomAction::CommandPalette,
                CustomAction::NavigationPalette,
                CustomAction::LaunchConfigPalette,
                CustomAction::History,
                CustomAction::IncreaseFontSize,
                CustomAction::DecreaseFontSize,
                CustomAction::ResetFontSize,
            ],
        ),
        make_new_tab_menu(ctx),
        local_menu(
            "命令块",
            &[
                CustomAction::ClearBlocks,
                CustomAction::SelectBlockAbove,
                CustomAction::SelectBlockBelow,
                CustomAction::SelectAllBlocks,
                CustomAction::ToggleBookmarkBlock,
                CustomAction::FindWithinBlock,
                CustomAction::CopyBlock,
                CustomAction::CopyBlockCommand,
                CustomAction::CopyBlockOutput,
            ],
        ),
        make_new_window_menu(),
    ])
}

pub fn dock_menu() -> Menu {
    Menu::new(
        "新建窗口",
        vec![MenuItem::Custom(CustomMenuItem::new(
            "新建窗口",
            move |ctx| {
                ctx.dispatch_global_action("root_view:open_new", &());
                ctx.dispatch_global_action("workspace:save_app", &());
            },
            no_updates,
            Some(Keystroke::parse("cmd-n").expect("Valid keystroke")),
        ))],
    )
}

fn custom_shortcut(action: CustomAction) -> Option<Keystroke> {
    trigger_to_keystroke(&Trigger::Custom(action.into()))
}

fn default_name(action: CustomAction, ctx: &AppContext) -> String {
    ctx.description_for_custom_action(action.into(), bindings::MAC_MENUS_CONTEXT)
        .unwrap_or_else(|| {
            debug_assert!(false, "action should have a name: {action:?}");
            "<NO DESCRIPTION>".into()
        })
}

/// Return a Custom Menu Item whose CustomAction can be updated and
/// whose checkmark status is determined by
/// the bool result of should_be_checked, a provided closure
fn updateable_custom_item_with_checkmark(
    action: CustomAction,
    ctx: &AppContext,
    should_be_checked: Box<CheckmarkStatusGetter>,
) -> MenuItem {
    MenuItem::Custom(CustomMenuItem::new(
        &default_name(action, ctx),
        custom_action_dispatcher(action),
        custom_action_updater(action, should_be_checked),
        custom_shortcut(action),
    ))
}

/// Return a Custom Menu Item whose CustomAction can be updated
/// and is always unchecked
fn updateable_custom_item_without_checkmark(action: CustomAction, ctx: &AppContext) -> MenuItem {
    updateable_custom_item_with_checkmark(action, ctx, Box::new(|_| false))
}

fn make_new_tab_menu(ctx: &AppContext) -> Menu {
    let items = vec![
        updateable_custom_item_without_checkmark(CustomAction::RenameTab, ctx),
        MenuItem::Separator,
        updateable_custom_item_without_checkmark(CustomAction::SplitPaneRight, ctx),
        updateable_custom_item_without_checkmark(CustomAction::SplitPaneLeft, ctx),
        updateable_custom_item_without_checkmark(CustomAction::SplitPaneDown, ctx),
        updateable_custom_item_without_checkmark(CustomAction::SplitPaneUp, ctx),
        MenuItem::Separator,
        updateable_custom_item_without_checkmark(CustomAction::MoveTabLeft, ctx),
        updateable_custom_item_without_checkmark(CustomAction::MoveTabRight, ctx),
        MenuItem::Separator,
        updateable_custom_item_without_checkmark(CustomAction::CycleNextSession, ctx),
        updateable_custom_item_without_checkmark(CustomAction::CyclePrevSession, ctx),
        MenuItem::Separator,
        updateable_custom_item_without_checkmark(CustomAction::ActivateNextPane, ctx),
        updateable_custom_item_without_checkmark(CustomAction::ActivatePreviousPane, ctx),
        MenuItem::Separator,
        updateable_custom_item_without_checkmark(CustomAction::ToggleMaximizePane, ctx),
        MenuItem::Separator,
        updateable_custom_item_without_checkmark(CustomAction::CloseTab, ctx),
        updateable_custom_item_without_checkmark(CustomAction::CloseOtherTabs, ctx),
        updateable_custom_item_without_checkmark(CustomAction::CloseTabsRight, ctx),
    ];
    Menu::new("Tab", items)
}

fn make_new_window_menu() -> Menu {
    Menu::new(
        "窗口",
        vec![
            MenuItem::Standard(StandardAction::Minimize),
            MenuItem::Standard(StandardAction::Zoom),
            MenuItem::Standard(StandardAction::ToggleFullScreen),
            MenuItem::Separator,
            MenuItem::Standard(StandardAction::BringAllToFront),
        ],
    )
}

/// \return a callback that dispatches a CustomAction, appropriate for plugging into a CustomMenuItem.
fn custom_action_dispatcher(action: CustomAction) -> impl Fn(&mut AppContext) + 'static {
    move |ctx| {
        if let Some(wid) = WindowManager::handle(ctx).as_ref(ctx).active_window() {
            ctx.dispatch_custom_action(action, wid)
        }
    }
}

/// Dispatch events to open the user's default tab type in the active window
/// or make a new window if there is no active window.
fn open_new_default_tab_or_window(ctx: &mut AppContext) {
    match WindowManager::handle(ctx).as_ref(ctx).active_window() {
        Some(wid) => ctx.dispatch_custom_action(CustomAction::NewTab, wid),
        _ => open_new_window(ctx),
    }
}

/// Dispatch event to open a new Warp window
fn open_new_window(ctx: &mut AppContext) {
    ctx.dispatch_global_action("root_view:open_new", &());
    ctx.dispatch_global_action("workspace:save_app", &());
}

/// No-op updater function for custom menu items that never change.
fn no_updates(_: &MenuItemProperties, _: &mut AppContext) -> MenuItemPropertyChanges {
    Default::default()
}

/// \return a callback that updates a custom action based menu item based on the
/// current keybinding context:
/// 1) Whether the item should be enabled / disabled
/// 2) The current keystroke bound to the item (either the default or a custom one)
/// 3) The name of the item
///
/// This updated is called by the mac menu system before the menu is opened.
///
/// Note, that correctly disabling the key binding is important not just for limiting
/// what a user can do in a given context, but also because if the keybinding is not
/// disabled correctly, the mac menu system will capture key events when they should
/// be flowing into the underlying views (e.g. ctrl-c needs to flow directly to the
/// alt grid in emacs, whereas if our editor is active it's ok to dispatch a custom action)
fn custom_action_updater(
    action: CustomAction,
    checkmark_status: Box<CheckmarkStatusGetter>,
) -> impl Fn(&MenuItemProperties, &mut AppContext) -> MenuItemPropertyChanges + 'static {
    move |_props, ctx| {
        let mut changes = MenuItemPropertyChanges::default();
        ctx.update_custom_action_binding(action.into(), |binding| {
            changes.disabled = Some(binding.is_none());
            if let Some(binding) = binding {
                if let Some(description) = binding.description {
                    changes.name = Some(
                        description
                            .resolve(ctx, bindings::MAC_MENUS_CONTEXT)
                            .into_owned(),
                    );
                }
                changes.keystroke = Some(bindings::trigger_to_keystroke(binding.trigger));
            }
        });

        changes.checked = Some(checkmark_status(ctx));

        changes
    }
}

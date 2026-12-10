use std::collections::{HashMap, VecDeque};
use std::str::FromStr;
use std::sync::Arc;

use anyhow::{Result, bail};
use diesel::result::Error;
use diesel::sqlite::SqliteConnection;
use diesel::{
    BelongingToDsl, Connection, ExpressionMethods, GroupedBy, OptionalExtension, QueryDsl,
    RunQueryDsl, SelectableHelper,
};
use num_traits::FromPrimitive;
use pathfinder_geometry::rect::RectF;
use pathfinder_geometry::vector::Vector2F;
use warp_errors::report_error;
use warpui::platform::FullscreenState;
use warpui::windowing::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH};

use super::mark_session_restore_incomplete;
use crate::app_state::{
    AppState, BranchSnapshot, LeafContents, LeafSnapshot, PaneFlex, PaneNodeSnapshot,
    SettingsPaneSnapshot, SplitDirection, TabGroupSnapshot, TabSnapshot, TerminalPaneSnapshot,
    WindowSnapshot,
};
use crate::persistence::block_list::get_all_restored_blocks;
use crate::persistence::model::{
    self, NewApp, NewTab, NewTabGroup, NewWindow, SETTINGS_PANE_KIND, TERMINAL_PANE_KIND, Tab,
    TabGroup, Window,
};
use crate::persistence::schema;
use crate::settings_view::SettingsSection;
use crate::tab::SelectedTabColor;
use crate::terminal::ShellLaunchData;
use crate::themes::theme::AnsiColorIdentifier;
use crate::workspace::tab_group::TabGroupId;

struct SaveAppStateNodeTraversal<'a> {
    node: &'a PaneNodeSnapshot,
    flex: Option<f32>,
    parent_pane_node_id: Option<i32>,
}

fn has_persisted_contents(node: &PaneNodeSnapshot) -> bool {
    match node {
        PaneNodeSnapshot::Branch(branch) => branch
            .children
            .iter()
            .any(|(_, child)| has_persisted_contents(child)),
        PaneNodeSnapshot::Leaf(_) => true,
    }
}

// Saves the app state snapshot in the sqlite database. Removes any old app state.
// Does so in a transaction so we're never in a partial state.
pub(super) fn save_app_state(conn: &mut SqliteConnection, app_state: &AppState) -> Result<()> {
    conn.transaction::<(), Error, _>(|conn| {
        // Remove old app state
        diesel::delete(schema::app::dsl::app).execute(conn)?;
        diesel::delete(schema::terminal_panes::dsl::terminal_panes).execute(conn)?;
        diesel::delete(schema::settings_panes::dsl::settings_panes).execute(conn)?;
        diesel::delete(schema::pane_leaves::dsl::pane_leaves).execute(conn)?;
        diesel::delete(schema::pane_branches::dsl::pane_branches).execute(conn)?;
        diesel::delete(schema::pane_nodes::dsl::pane_nodes).execute(conn)?;
        diesel::delete(schema::tabs::dsl::tabs).execute(conn)?;
        diesel::delete(schema::tab_groups::dsl::tab_groups).execute(conn)?;
        diesel::delete(schema::windows::dsl::windows).execute(conn)?;

        let mut active_window_id = None;

        for (idx, window) in app_state.windows.iter().enumerate() {
            let mut active_tab_index = 0;
            let persisted_tabs: Vec<_> = window
                .tabs
                .iter()
                .enumerate()
                .filter_map(|(idx, tab)| {
                    if !has_persisted_contents(&tab.root) {
                        return None;
                    }
                    active_tab_index += usize::from(idx < window.active_tab_index);
                    Some(tab)
                })
                .collect();
            let active_tab_index: i32 = active_tab_index
                .min(persisted_tabs.len().saturating_sub(1))
                .try_into()
                .unwrap_or(0);

            // In the database each individual field is nullable but in practice these
            // fields are either all null or all non-null as they together represent
            // the stored window bound. Bounds smaller than the platform minimum
            // window size are treated as missing so that we fall back to default
            // geometry on restore instead of replaying a corrupt size (see GH#10083).
            let (window_width, window_height, origin_x, origin_y) = match window.bounds {
                Some(rect)
                    if rect.size().x() >= MIN_WINDOW_WIDTH
                        && rect.size().y() >= MIN_WINDOW_HEIGHT =>
                {
                    (
                        Some(rect.size().x()),
                        Some(rect.size().y()),
                        Some(rect.origin().x()),
                        Some(rect.origin().y()),
                    )
                }
                _ => (None, None, None, None),
            };

            let new_window = NewWindow {
                active_tab_index,
                window_width,
                window_height,
                origin_x,
                origin_y,
                quake_mode: window.quake_mode,
                universal_search_width: window.universal_search_width,

                vertical_tabs_panel_open: window.vertical_tabs_panel_open,
                fullscreen_state: window.fullscreen_state as i32,
            };
            diesel::insert_into(schema::windows::dsl::windows)
                .values(new_window)
                .execute(conn)?;

            // We cannot directly return the id from the insert so perform
            // a second query for the id https://github.com/diesel-rs/diesel/issues/771.
            let window_id: i32 = schema::windows::dsl::windows
                .select(schema::windows::columns::id)
                .order(schema::windows::columns::id.desc())
                .first(conn)?;

            if app_state
                .active_window_index
                .map(|id| id == idx)
                .unwrap_or(false)
            {
                active_window_id = Some(window_id)
            }

            // Insert tab groups first so we can map each `TabGroupId` to a
            // DB row id when inserting the tabs below.
            let mut tab_group_row_ids: HashMap<TabGroupId, i32> = HashMap::new();
            if !window.tab_groups.is_empty() {
                let new_tab_groups: Vec<NewTabGroup> = window
                    .tab_groups
                    .iter()
                    .map(|group| NewTabGroup {
                        window_id,
                        name: group.name.clone(),
                        color: match group.color {
                            SelectedTabColor::Unset => None,
                            _ => serde_yaml::to_string(&group.color).ok(),
                        },
                        collapsed: group.collapsed,
                        pinned: group.pinned,
                    })
                    .collect();
                diesel::insert_into(schema::tab_groups::dsl::tab_groups)
                    .values(new_tab_groups)
                    .execute(conn)?;

                // SQLite assigns ids in insertion order, so the inserted rows
                // share the order of `window.tab_groups`.
                let inserted_ids: Vec<i32> = schema::tab_groups::dsl::tab_groups
                    .filter(schema::tab_groups::columns::window_id.eq(window_id))
                    .select(schema::tab_groups::columns::id)
                    .order(schema::tab_groups::columns::id.asc())
                    .load(conn)?;
                for (group, row_id) in window.tab_groups.iter().zip(inserted_ids.iter()) {
                    tab_group_row_ids.insert(group.id, *row_id);
                }
            }

            let tabs: Vec<NewTab> = persisted_tabs
                .iter()
                .map(|tab| NewTab {
                    window_id,
                    custom_title: tab.custom_title.clone(),
                    // We only persist and restore the selected color here
                    // (the default color based on the pwd is separately persisted and then applied on-restore)
                    color: match tab.selected_color {
                        // Keep the column NULL for the common no-override case
                        SelectedTabColor::Unset => None,
                        _ => serde_yaml::to_string(&tab.selected_color).ok(),
                    },
                    tab_group_id: tab
                        .group_id
                        .and_then(|group_id| tab_group_row_ids.get(&group_id).copied()),
                    pinned: tab.pinned,
                })
                .collect();

            diesel::insert_into(schema::tabs::dsl::tabs)
                .values(tabs)
                .execute(conn)?;

            // Same ID issue as above.
            let tab_ids: Vec<i32> = schema::tabs::dsl::tabs
                .filter(schema::tabs::columns::window_id.eq(window_id))
                .select(schema::tabs::columns::id)
                .order(schema::tabs::columns::id.desc())
                .load(conn)?;

            // Since we retrieved the tab ids in descending order, we need to reverse them when we
            // iterate to restore the correct order.
            for (tab_id, tab) in tab_ids.iter().rev().zip(persisted_tabs) {
                let mut pane_nodes = VecDeque::new();
                pane_nodes.push_back(SaveAppStateNodeTraversal {
                    node: &tab.root,
                    flex: None,
                    parent_pane_node_id: None,
                });

                while !pane_nodes.is_empty() {
                    let SaveAppStateNodeTraversal {
                        node: pane_node,
                        flex,
                        parent_pane_node_id,
                    } = pane_nodes.pop_front().expect("Should have node");

                    // Skip leaves whose content types don't get a
                    // corresponding `pane_leaves` row on save. Otherwise the
                    // `pane_nodes` insert below would create an orphan row
                    // (is_leaf=true, but no matching row in `pane_leaves`),
                    // and `read_node` would fail to resolve the leaf on
                    // restore, causing the entire surrounding tab to be
                    // dropped. See `LeafContents::is_persisted`.
                    if !has_persisted_contents(pane_node) {
                        continue;
                    }

                    let is_leaf = matches!(pane_node, PaneNodeSnapshot::Leaf(_));
                    let new_pane_node = model::NewPaneNode {
                        tab_id: *tab_id,
                        parent_pane_node_id,
                        flex,
                        is_leaf,
                    };

                    diesel::insert_into(schema::pane_nodes::dsl::pane_nodes)
                        .values(new_pane_node)
                        .execute(conn)?;

                    // Same ID issue as above.
                    let pane_node_id = schema::pane_nodes::dsl::pane_nodes
                        .select(schema::pane_nodes::columns::id)
                        .order(schema::pane_nodes::columns::id.desc())
                        .first(conn)?;
                    match pane_node {
                        PaneNodeSnapshot::Branch(pane_group) => {
                            let new_pane_branch = model::NewPaneBranch {
                                pane_node_id,
                                horizontal: pane_group.direction == SplitDirection::Horizontal,
                            };
                            diesel::insert_into(schema::pane_branches::dsl::pane_branches)
                                .values(new_pane_branch)
                                .execute(conn)?;

                            for (flex, child_pane_node) in &pane_group.children {
                                pane_nodes.push_back(SaveAppStateNodeTraversal {
                                    node: child_pane_node,
                                    flex: Some(flex.0),
                                    parent_pane_node_id: Some(pane_node_id),
                                });
                            }
                        }
                        PaneNodeSnapshot::Leaf(pane) => {
                            save_pane_state(conn, pane_node_id, pane)?;
                        }
                    }
                }
            }
        }

        let new_app = NewApp { active_window_id };

        diesel::insert_into(schema::app::dsl::app)
            .values(new_app)
            .execute(conn)?;

        Ok(())
    })?;
    Ok(())
}

/// Saves the state of an individual pane, after the corresponding `pane_nodes` entry
/// has been written.
fn save_pane_state(
    conn: &mut SqliteConnection,
    id: i32,
    snapshot: &LeafSnapshot,
) -> Result<(), Error> {
    // The pane_leaves row must be inserted first to satisfy foreign key constraints on the
    // kind-specific tables.
    let kind = match &snapshot.contents {
        LeafContents::Terminal(_) => TERMINAL_PANE_KIND,
        LeafContents::Settings(_) => SETTINGS_PANE_KIND,
    };

    let leaf = model::NewPane {
        pane_node_id: id,
        kind: kind.into(),
        is_focused: snapshot.is_focused,
        custom_vertical_tabs_title: snapshot.custom_vertical_tabs_title.clone(),
    };

    diesel::insert_into(schema::pane_leaves::dsl::pane_leaves)
        .values(leaf)
        .execute(conn)?;

    match &snapshot.contents {
        LeafContents::Terminal(terminal_snapshot) => {
            let terminal = model::NewTerminalPane {
                id,
                uuid: terminal_snapshot.uuid.clone(),
                cwd: terminal_snapshot.cwd.clone(),
                is_active: terminal_snapshot.is_active,
                shell_launch_data: terminal_snapshot
                    .shell_launch_data
                    .as_ref()
                    .and_then(|shell| serde_json::to_string(shell).ok()),
            };

            diesel::insert_into(schema::terminal_panes::dsl::terminal_panes)
                .values(terminal)
                .execute(conn)?;
        }
        LeafContents::Settings(settings_pane_snapshot) => {
            let current_page = match settings_pane_snapshot {
                SettingsPaneSnapshot::Local { current_page, .. } => current_page,
            };

            let settings_pane = model::NewSettingsPane {
                id,
                current_page: current_page.to_string(),
            };

            diesel::insert_into(schema::settings_panes::dsl::settings_panes)
                .values(settings_pane)
                .execute(conn)?;
        }
    }

    Ok(())
}

fn read_root_node(conn: &mut SqliteConnection, tab_id_val: i32) -> Result<PaneNodeSnapshot> {
    use schema::pane_nodes::dsl::*;

    let pane_node: model::PaneNode = schema::pane_nodes::dsl::pane_nodes
        .filter(tab_id.eq(tab_id_val))
        .filter(parent_pane_node_id.is_null())
        .first(conn)?;
    read_node(conn, pane_node)
}

/// Reads a saved node back into a snapshot.
fn read_node(conn: &mut SqliteConnection, node: model::PaneNode) -> Result<PaneNodeSnapshot> {
    match node.is_leaf {
        true => {
            let pane = schema::pane_leaves::dsl::pane_leaves
                .filter(schema::pane_leaves::columns::pane_node_id.eq(node.id))
                .first::<model::PaneLeaf>(conn)?;

            let contents = match pane.kind.as_ref() {
                TERMINAL_PANE_KIND => {
                    let terminal_pane = schema::terminal_panes::dsl::terminal_panes
                        .find(node.id)
                        .select(model::TerminalPane::as_select())
                        .first(conn)?;

                    let shell_launch_data: Option<ShellLaunchData> = terminal_pane
                        .shell_launch_data
                        .and_then(|shell_str| serde_json::from_str(&shell_str).ok());
                    LeafContents::Terminal(TerminalPaneSnapshot {
                        uuid: terminal_pane.uuid,
                        cwd: terminal_pane.cwd,
                        is_active: terminal_pane.is_active,
                        shell_launch_data,
                    })
                }
                SETTINGS_PANE_KIND => {
                    let settings_pane = schema::settings_panes::dsl::settings_panes
                        .find(node.id)
                        .select(model::SettingsPane::as_select())
                        .first(conn)?;

                    let current_page = SettingsSection::from_str(&settings_pane.current_page)
                        .ok()
                        .unwrap_or_default();
                    LeafContents::Settings(SettingsPaneSnapshot::Local {
                        current_page,
                        search_query: None,
                    })
                }
                other => bail!("Unrecognized pane kind: {other}"),
            };

            Ok(PaneNodeSnapshot::Leaf(LeafSnapshot {
                is_focused: pane.is_focused,
                custom_vertical_tabs_title: pane.custom_vertical_tabs_title,
                contents,
            }))
        }
        false => {
            let pane_branch = schema::pane_branches::dsl::pane_branches
                .filter(schema::pane_branches::columns::pane_node_id.eq(node.id))
                .first::<model::PaneBranch>(conn)?;

            let child_nodes = schema::pane_nodes::dsl::pane_nodes
                .filter(schema::pane_nodes::columns::parent_pane_node_id.eq(node.id))
                .order(schema::pane_nodes::columns::id.asc())
                .load::<model::PaneNode>(conn)?;

            let mut children = Vec::new();
            for child_node in child_nodes {
                let flex = PaneFlex(child_node.flex.unwrap_or(1.));
                children.push((flex, read_node(conn, child_node)?));
            }

            let direction = match pane_branch.horizontal {
                true => SplitDirection::Horizontal,
                false => SplitDirection::Vertical,
            };
            Ok(match children.len() {
                0 => bail!("Split pane {} has no children", node.id),
                1 => children.remove(0).1,
                _ => PaneNodeSnapshot::Branch(BranchSnapshot {
                    direction,
                    children,
                }),
            })
        }
    }
}

pub(super) fn read_app_state(conn: &mut SqliteConnection) -> Result<AppState, Error> {
    use schema::windows::dsl::*;

    let active_window_id = schema::app::dsl::app
        .select(schema::app::dsl::active_window_id)
        .first::<Option<i32>>(conn)
        .optional()?
        .flatten();
    let db_windows = windows.select(Window::as_select()).load::<Window>(conn)?;

    let mut active_window_index: Option<usize> = None;

    let db_tabs = Tab::belonging_to(&db_windows)
        .order_by(schema::tabs::columns::id.asc())
        .load::<Tab>(conn)?
        .grouped_by(&db_windows);

    let db_tab_groups = TabGroup::belonging_to(&db_windows)
        .order_by(schema::tab_groups::columns::id.asc())
        .load::<TabGroup>(conn)?
        .grouped_by(&db_windows);

    let saved_windows: Vec<_> = db_windows
        .into_iter()
        .enumerate()
        .zip(db_tabs)
        .zip(db_tab_groups)
        .map(
            |(((idx, window), tabs_for_window), tab_groups_for_window)| {
                // Mint a fresh `TabGroupId` per row and build a `row id -> TabGroupId`
                // map so tabs can be reattached to their group below.
                let mut tab_group_id_by_row_id: HashMap<i32, TabGroupId> = HashMap::new();
                let mut tab_groups_snapshots: Vec<TabGroupSnapshot> = Vec::new();
                for group in tab_groups_for_window {
                    let tab_group_id = TabGroupId::new();
                    tab_group_id_by_row_id.insert(group.id, tab_group_id);
                    let color = group
                        .color
                        .as_deref()
                        .and_then(|s| serde_yaml::from_str::<SelectedTabColor>(s).ok())
                        .unwrap_or_default();
                    tab_groups_snapshots.push(TabGroupSnapshot {
                        id: tab_group_id,
                        name: group.name,
                        color,
                        collapsed: group.collapsed,
                        pinned: group.pinned,
                    });
                }
                let original_tab_index = usize::try_from(window.active_tab_index).unwrap_or(0);
                let mut tab_index = 0;
                let saved_tabs: Vec<_> = tabs_for_window
                    .into_iter()
                    .enumerate()
                    .filter_map(|(idx, tab)| {
                        let root = match read_root_node(conn, tab.id) {
                            Ok(root) => root,
                            Err(err) => {
                                report_error!(err.context(format!(
                                    "Failed to restore panes for tab {}; skipping it",
                                    tab.id
                                )));
                                mark_session_restore_incomplete();
                                return None;
                            }
                        };
                        if idx < original_tab_index {
                            tab_index += 1;
                        }
                        let group_id = tab
                            .tab_group_id
                            .and_then(|row_id| tab_group_id_by_row_id.get(&row_id).copied());
                        Some(TabSnapshot {
                            root,
                            custom_title: tab.custom_title,
                            default_directory_color: None,
                            selected_color: tab
                                .color
                                .as_deref()
                                .and_then(|s| {
                                    serde_yaml::from_str::<SelectedTabColor>(s)
                                        .ok()
                                        .or_else(|| {
                                            // Fall back to the old format which stored a bare AnsiColorIdentifier
                                            serde_yaml::from_str::<AnsiColorIdentifier>(s)
                                                .ok()
                                                .map(SelectedTabColor::Color)
                                        })
                                })
                                .unwrap_or_default(),

                            group_id,
                            pinned: tab.pinned,
                        })
                    })
                    .collect();

                if active_window_id
                    .map(|window_id| window.id == window_id)
                    .unwrap_or(false)
                {
                    active_window_index = Some(idx);
                }

                let tab_index = tab_index.min(saved_tabs.len().saturating_sub(1));

                let fullscreen_state_val =
                    FullscreenState::from_i32(window.fullscreen_state).unwrap_or_default();

                // The origin and size of the bound should be all null or all non-null.
                // Reject bounds smaller than the platform minimum window size so users
                // with already-corrupted window bounds (see GH#10083) restore to
                // default geometry instead of a sliver.
                let bounds = match (
                    window.window_width,
                    window.window_height,
                    window.origin_x,
                    window.origin_y,
                ) {
                    (Some(mut width), Some(mut height), Some(x), Some(y))
                        if width >= MIN_WINDOW_WIDTH && height >= MIN_WINDOW_HEIGHT =>
                    {
                        // When fullscreen or maximized, the `inner_size` we snapshotted will be the
                        // size of the full screen. This will cause problems with winit. When you set
                        // maximized/fullscreen, setting the inner_size will by the size the window
                        // takes _after_ the user toggles _out_ of fullscreen/maximized. Therefore, we
                        // don't want to set the size to take the full screen because the window will
                        // appear to remain in maximized/fullscreen. We multiply each dimension by 0.8
                        // to prevent taking the full screen while choosing a reasonable size.
                        if !cfg!(target_os = "macos")
                            && fullscreen_state_val != FullscreenState::Normal
                        {
                            width *= 0.8;
                            height *= 0.8;
                        }
                        Some(RectF::new(
                            Vector2F::new(x, y),
                            Vector2F::new(width, height),
                        ))
                    }
                    _ => None,
                };

                WindowSnapshot {
                    tabs: saved_tabs,
                    active_tab_index: tab_index,
                    quake_mode: window.quake_mode,
                    bounds,
                    universal_search_width: window.universal_search_width,

                    vertical_tabs_panel_open: window.vertical_tabs_panel_open,
                    fullscreen_state: fullscreen_state_val,

                    tab_groups: tab_groups_snapshots,
                }
            },
        )
        .collect();

    let block_lists = Arc::new(get_all_restored_blocks(conn)?);
    Ok(AppState {
        windows: saved_windows,
        active_window_index,
        block_lists,
    })
}

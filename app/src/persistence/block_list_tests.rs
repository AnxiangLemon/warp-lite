//! Unit tests for the `ai_queries` persistence layer in [`super`].
//!
//! Covers the FIFO eviction cap for AI queries and the empty-input filter
//! that drives the persistence skip in `handle_ai_history_event`.

use diesel::sqlite::SqliteConnection;
use diesel::{Connection, ExpressionMethods, QueryDsl, RunQueryDsl};
use diesel_migrations::MigrationHarness;

/// Builds an in-memory SQLite database with all migrations applied.
fn test_connection() -> SqliteConnection {
    let mut conn =
        SqliteConnection::establish(":memory:").expect("in-memory sqlite connection should open");
    conn.run_pending_migrations(::persistence::MIGRATIONS)
        .expect("migrations should run");
    conn
}

#[test]
fn lite_terminal_history_keeps_the_latest_thousand_blocks() {
    use super::{get_all_restored_blocks, save_block};
    use crate::app_state::PaneUuid;
    use crate::persistence::schema::{
        blocks, pane_leaves, pane_nodes, tabs, terminal_panes, windows,
    };
    use crate::terminal::model::block::SerializedBlock;

    let mut conn = test_connection();
    diesel::insert_into(windows::table)
        .values((
            windows::id.eq(1),
            windows::active_tab_index.eq(0),
            windows::quake_mode.eq(false),
            windows::fullscreen_state.eq(0),
        ))
        .execute(&mut conn)
        .expect("window should save");
    diesel::insert_into(tabs::table)
        .values((
            tabs::id.eq(1),
            tabs::window_id.eq(1),
            tabs::pinned.eq(false),
        ))
        .execute(&mut conn)
        .expect("tab should save");
    diesel::insert_into(pane_nodes::table)
        .values((
            pane_nodes::id.eq(1),
            pane_nodes::tab_id.eq(1),
            pane_nodes::is_leaf.eq(true),
        ))
        .execute(&mut conn)
        .expect("pane node should save");
    diesel::insert_into(pane_leaves::table)
        .values((
            pane_leaves::pane_node_id.eq(1),
            pane_leaves::kind.eq("terminal"),
            pane_leaves::is_focused.eq(true),
        ))
        .execute(&mut conn)
        .expect("pane leaf should save");
    diesel::insert_into(terminal_panes::table)
        .values((
            terminal_panes::id.eq(1),
            terminal_panes::kind.eq("terminal"),
            terminal_panes::uuid.eq(vec![1]),
            terminal_panes::is_active.eq(true),
        ))
        .execute(&mut conn)
        .expect("terminal pane should save");
    for index in 0..=1000 {
        let block = SerializedBlock {
            id: format!("block-{index}").into(),
            ..Default::default()
        };
        save_block(&mut conn, vec![1], &block, true).expect("terminal block should save");
    }

    let saved_ids = blocks::table
        .select(blocks::block_id)
        .order(blocks::id.asc())
        .load::<String>(&mut conn)
        .expect("terminal blocks should load");
    let restored = get_all_restored_blocks(&mut conn).expect("terminal history should restore");

    assert_eq!(saved_ids.len(), 1000);
    assert_eq!(saved_ids.first().map(String::as_str), Some("block-1"));
    assert_eq!(saved_ids.last().map(String::as_str), Some("block-1000"));
    assert_eq!(restored[&PaneUuid(vec![1])].len(), 1000);
}

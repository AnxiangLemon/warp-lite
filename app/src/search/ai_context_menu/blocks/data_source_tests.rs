use chrono::{Duration, Local};
use fuzzy_match::FuzzyMatchResult;
use warp_core::command::ExitCode;
use warpui::{App, SingletonEntity};

use crate::search::ai_context_menu::blocks::data_source::BlockDataSource;
use crate::search::ai_context_menu::blocks::search_item::BlockSearchItem;
use crate::search::data_source::Query;
use crate::search::item::SearchItem;
use crate::search::mixer::SyncDataSource;
use crate::terminal::model::block::BlockId;
use crate::test_util::terminal::{add_window_with_id_and_terminal, add_window_with_terminal};
use crate::workspace::ActiveSession;

/// Helper to create a `BlockSearchItem` with the given parameters.
fn make_block_search_item(
    command: &str,
    completed_ts: Option<chrono::DateTime<Local>>,
    score: i64,
    is_active_session: bool,
) -> BlockSearchItem {
    BlockSearchItem {
        block_id: BlockId::new(),
        command: command.to_string(),
        directory: None,
        exit_code: ExitCode::from(0),
        output_lines: vec![],
        completed_ts,
        match_result: FuzzyMatchResult {
            score,
            matched_indices: vec![],
        },
        is_active_session,
    }
}

#[test]
fn fuzzy_query_within_same_session_higher_fuzzy_score_wins() {
    // Both blocks are active-session, but one has a much better fuzzy score
    let better_match = make_block_search_item("cargo test", None, 9000, true);
    let worse_match = make_block_search_item("cat README.md", None, 3000, true);

    // Same tier, so score should determine ordering
    assert_eq!(better_match.priority_tier(), worse_match.priority_tier());
    assert!(
        better_match.score() > worse_match.score(),
        "Expected higher fuzzy score to win within same tier. \
         Better: {}, Worse: {}",
        better_match.score(),
        worse_match.score(),
    );
}

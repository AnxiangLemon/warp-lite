use chrono::Local;
use fuzzy_match::FuzzyMatchResult;
use warp_core::command::ExitCode;

use crate::search::ai_context_menu::blocks::search_item::BlockSearchItem;
use crate::search::item::SearchItem;
use crate::terminal::model::block::BlockId;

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

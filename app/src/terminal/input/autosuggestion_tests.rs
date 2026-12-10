use super::*;

#[test]
fn history_candidates_prefer_the_working_directory_then_recency() {
    let mut older_local = HistoryEntry::command_only("git status");
    older_local.pwd = Some("/current".into());
    let mut newer_local = HistoryEntry::command_only("git switch");
    newer_local.pwd = Some("/current".into());
    let entries = [
        older_local,
        HistoryEntry::command_only("git show"),
        newer_local,
        HistoryEntry::command_only("git stash"),
        HistoryEntry::command_only("pwd"),
    ];

    let commands: Vec<_> =
        find_potential_autosuggestions_from_history(entries.iter(), "git s", Some("/current"))
            .into_iter()
            .map(|entry| entry.command)
            .collect();

    assert_eq!(
        commands,
        ["git switch", "git status", "git stash", "git show"]
    );
}

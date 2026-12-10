use super::*;

#[test]
fn test_has_horizontal_split() {
    let terminal = PaneNodeSnapshot::Leaf(LeafSnapshot {
        is_focused: true,
        custom_vertical_tabs_title: None,
        contents: LeafContents::Terminal(TerminalPaneSnapshot {
            uuid: vec![1],
            cwd: None,
            shell_launch_data: None,
            is_active: true,
        }),
    });
    assert!(!terminal.has_horizontal_split());

    let horizontal_split = PaneNodeSnapshot::Branch(BranchSnapshot {
        direction: SplitDirection::Horizontal,
        children: vec![(PaneFlex(1.), terminal.clone()), (PaneFlex(1.), terminal)],
    });
    assert!(horizontal_split.has_horizontal_split());
}

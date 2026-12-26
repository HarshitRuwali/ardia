#[test]
fn moving_a_pinned_group_to_another_profile_keeps_pins_on_top_in_other_windows() {
    use Op::*;
    let empty = Box::new(Crafted {
        tabs: Vec::new(),
        groups: Vec::new(),
        folders: 0,
        splits: Vec::new(),
        active: None,
        wild: false,
    });
    replay(&[
        GroupTabs(vec![0], false),
        NewNestedGroup(0),
        NewTab(0, false, None, false),
        TearOff(vec![10]),
        Activate(0),
        PinTabs(vec![14], 1),
        RestoreCrafted(0, empty, false),
        DropTabsInProfile(vec![31], 0, None, Lane::List(None)),
        CreateProfile,
        OpenWindow(2, false),
        Navigate(160),
        Close(vec![123, 45], false),
        Pin(19, 1),
        NewTab(20, false, None, false),
        PinTabs(vec![44, 141], 2),
        MoveTabsToProfile(vec![136, 14], 73, None, false),
        NewTab(61, false, None, false),
        SplitPane(0, 0),
        GroupTabs(vec![77], false),
        TearOff(vec![27]),
        ForgetTabs(vec![206]),
        SplitPane(0, 0),
        NewTab(0, false, None, false),
        Close(vec![18, 64], false),
        Pin(172, 2),
        MoveGroupToProfile(55, 30, false),
    ]);
}

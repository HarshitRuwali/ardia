
#[test]
fn replay_lost_tab() {
    let ops = vec![Op::OpenWindow(0, false), Op::Peek(91), Op::PromotePeek(181), Op::NewTab(35, false, None, false), Op::ForgetTabs(vec![17]), Op::DropPinnedRows(vec![3], Some(0)), Op::CreateProfile, Op::Reopen(None), Op::Commit(15, false), Op::DropTabsInProfile(vec![8], 104, None, Lane::Row), Op::Duplicate(105), Op::NewTab(138, false, None, false), Op::GroupTabs(vec![134, 31], false), Op::DuplicateGroup(55), Op::RestoreLayout(128, 29, false), Op::Pin(225, 2), Op::DropIntoSplit(213, 15, 0), Op::Move(42, 11, 0), Op::MoveGroupToProfile(103, 49, false), Op::Navigate(175), Op::DropIntoSplit(215, 58, 0), Op::TearOff(vec![22]), Op::UntidyTabs(1, 0, false), Op::DeleteProfile(1), Op::NewTab(24, false, None, false), Op::Unsplit(115), Op::OpenWindow(0, false), Op::OpenWindow(0, false), Op::CloseElsewhere(vec![14, 124], true)];
    if let Err(e) = keeps_the_state_consistent(&ops) { panic!("REPLAY {e}"); }
    println!("REPLAY passes");
}

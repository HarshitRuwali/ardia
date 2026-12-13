use super::*;

pub fn leaves_webkit_full_screen(command: Command) -> bool {
    use Command::*;
    matches!(
        command,
        NewTab
            | NewWindow
            | NewIncognitoWindow
            | NewLittleArdia
            | ReopenClosedTab
            | FocusCommandBar
            | CloseTab
            | CloseAllTabs
            | CloseDuplicateTabs
            | ShowHiddenTabs
            | CloseTabGroup
            | CloseWindow
            | NextTab
            | PreviousTab
            | SelectTab
            | SelectLastTab
            | DuplicateTab
            | RenameTab
            | ChangeTabIcon
            | TabSwitcher
            | SearchTabs
            | NewTabInGroup
            | ToggleSidebar
            | ToggleFullScreen
            | OpenSplitPane
            | OpenSplitPaneBelow
            | FocusNextPane
            | FocusPreviousPane
            | FindInPage
            | FindNext
            | FindPrevious
            | FindAndReplace
            | DevTools
            | ToggleDevTools
            | JavaScriptConsole
            | InspectElements
            | ViewSource
            | OpenSettings
            | ImportBrowserData
            | ShowHistory
            | ClearBrowsingData
            | ManageBookmarks
            | Downloads
            | KeyboardShortcuts
            | ShowOnboarding
            | ToolTour
            | ManageExtensions
            | ManagePlugins
            | Autofill
            | ReportProblem
            | SwitchProfile
            | NextProfile
            | PreviousProfile
            | NewProfile
            | OpenProfileMenu
            | Minimize
            | Print
            | PrintWithSystemDialog
            | SavePage
            | OpenFile
    )
}

pub fn defers_until_webkit_full_screen_exits(command: Command) -> bool {
    use Command::*;
    matches!(
        command,
        NewWindow
            | NewIncognitoWindow
            | NewLittleArdia
            | CloseWindow
            | OpenSettings
            | ImportBrowserData
            | KeyboardShortcuts
            | ShowOnboarding
            | ManageExtensions
            | ManagePlugins
            | Autofill
            | Minimize
            | Print
            | PrintWithSystemDialog
            | SavePage
            | OpenFile
    )
}

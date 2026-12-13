use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageUpdate {
    pub url: Option<String>,
    pub title: Option<String>,
    pub favicon: Option<Option<String>>,
    pub loading: Option<bool>,
    pub progress: Option<f32>,
    pub can_go_back: Option<bool>,
    pub can_go_forward: Option<bool>,
    pub audible: Option<bool>,
    pub discarded: Option<bool>,
    pub hidden_by_extension: Option<bool>,
    pub hiding_extension: Option<String>,
    pub theme_color: Option<Option<RgbaColor>>,
    pub icon_theme: Option<Option<IconTheme>>,
    pub security: Option<SecurityState>,
    pub unread_count: Option<u32>,
    pub blocked_requests: Option<u32>,
    pub engine_tab_id: Option<Option<String>>,
    pub fullscreen: Option<bool>,
    pub requested: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupPatch {
    pub name: Option<String>,
    pub icon: Option<Option<String>>,
    pub color: Option<Option<GroupColor>>,
    pub collapsed: Option<bool>,
    pub pinned: Option<bool>,
    pub shown_tab_ids: Option<Vec<TabId>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfilePatch {
    pub name: Option<String>,
    pub color: Option<ProfileColor>,
    pub icon: Option<Option<String>>,
    pub theme: Option<Option<Arc<ProfileTheme>>>,
    pub pinned_collapsed: Option<bool>,
    pub share_top_apps: Option<bool>,
    pub sync_tabs: Option<bool>,
    pub password_manager: Option<Option<String>>,
    pub hidden_tabs_notice: Option<(String, crate::profiles::HiddenTabsNotice)>,
}

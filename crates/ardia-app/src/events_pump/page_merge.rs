use ardia_state::actions::PageUpdate;

pub(super) fn merge_update(into: &mut PageUpdate, from: PageUpdate) {
    let PageUpdate {
        url,
        title,
        favicon,
        loading,
        progress,
        can_go_back,
        can_go_forward,
        audible,
        discarded,
        theme_color,
        icon_theme,
        security,
        unread_count,
        blocked_requests,
        engine_tab_id,
        fullscreen,
        requested,
        hidden_by_extension,
        hiding_extension,
    } = from;
    macro_rules! take {
        ($($field:ident),+) => {$(
            if $field.is_some() {
                into.$field = $field;
            }
        )+};
    }
    take!(
        url,
        title,
        favicon,
        loading,
        progress,
        can_go_back,
        can_go_forward,
        audible,
        discarded,
        theme_color,
        icon_theme,
        security,
        unread_count,
        blocked_requests,
        engine_tab_id,
        fullscreen,
        requested,
        hidden_by_extension,
        hiding_extension
    );
}

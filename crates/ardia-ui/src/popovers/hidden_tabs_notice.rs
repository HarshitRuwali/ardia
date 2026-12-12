use ardia_state::profiles::HiddenTabsNotice;
use ardia_state::windows::{Toast, ToastKind};
use ardia_state::{Action, ProfileId, ProfilePatch, WindowId};

use crate::host::UiHost;
use crate::settings::data::SettingsCall;

pub const NOTICE_ACTION: &str = "hiddenTabsNotice:";
pub const DISABLE_ACTION: &str = "hiddenTabsDisable:";
pub const KEEP_ACTION: &str = "hiddenTabsKeep:";
pub const TITLE: &str = "Access your hidden tabs";
pub const WHERE_TO_FIND: &str = "You can still find them with Show Hidden Tabs in the command bar.";
pub const ICON: &str = "eye.slash";
pub const DISABLE_TITLE: &str = "Disable Extension";
pub const KEEP_TITLE: &str = "Keep Tabs Hidden";
pub const SHOWN_COUNT: &str = "hidden_tabs_notices_shown";
pub const DISABLE_COUNT: &str = "hidden_tabs_notice_disables";
pub const KEEP_COUNT: &str = "hidden_tabs_notice_keeps";

pub fn message(name: Option<&str>) -> String {
    let who = match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("An extension, {name}, is"),
        None => "An extension is".to_owned(),
    };
    format!("{TITLE}\n{who} hiding some of your tabs. {WHERE_TO_FIND}")
}

pub fn notice_profile(window_profile: &ProfileId) -> ProfileId {
    if window_profile.is_incognito() {
        window_profile.incognito_original()
    } else {
        window_profile.clone()
    }
}

fn key(extension: &str, profile: &ProfileId) -> String {
    format!("{extension}@{profile}")
}

fn parse(key: &str) -> Option<(String, ProfileId)> {
    let (extension, profile) = key.split_once('@')?;
    (!extension.is_empty() && !profile.is_empty())
        .then(|| (extension.to_owned(), ProfileId::new(profile)))
}

pub fn is_notice(action: &str) -> bool {
    action.starts_with(NOTICE_ACTION)
}

pub fn buttons(action: &str) -> Option<Vec<(&'static str, String)>> {
    let key = action.strip_prefix(NOTICE_ACTION)?;
    Some(vec![
        (DISABLE_TITLE, format!("{DISABLE_ACTION}{key}")),
        (KEEP_TITLE, format!("{KEEP_ACTION}{key}")),
    ])
}

pub fn unanswered_extensions(host: &dyn UiHost, window: &WindowId) -> Vec<String> {
    if !host.shows_hidden_tabs() {
        return Vec::new();
    }
    let state = host.store().snapshot();
    let Some(browser) = state.window(window.as_str()) else {
        return Vec::new();
    };
    let Some(profile) = state.profile(notice_profile(&browser.profile_id).as_str()) else {
        return Vec::new();
    };
    let mut fresh: Vec<String> = Vec::new();
    for tab in state.view_tabs(window.as_str(), None) {
        let Some(extension) = tab
            .hiding_extension
            .as_deref()
            .filter(|_| tab.live.hidden_by_extension)
        else {
            continue;
        };
        if profile.hidden_tabs_notice(extension).is_none()
            && !fresh.iter().any(|seen| seen == extension)
        {
            fresh.push(extension.to_owned());
        }
    }
    fresh
}

pub fn offer(host: &dyn UiHost, window: &WindowId) {
    let fresh = unanswered_extensions(host, window);
    if fresh.is_empty() {
        return;
    }
    let state = host.store().snapshot();
    let Some(browser) = state.window(window.as_str()) else {
        return;
    };
    let profile = notice_profile(&browser.profile_id);
    let extensions = host.extensions(window);
    for extension in fresh {
        let action = format!("{NOTICE_ACTION}{}", key(&extension, &profile));
        if browser
            .chrome
            .toasts
            .iter()
            .any(|toast| toast.action.as_deref() == Some(action.as_str()))
        {
            continue;
        }
        let name = extensions.find(&extension).map(|item| item.name.clone());
        ardia_telemetry::counts::count(SHOWN_COUNT);
        host.dispatch(Action::UpdateProfile {
            profile: profile.clone(),
            patch: ProfilePatch {
                hidden_tabs_notice: Some((extension, HiddenTabsNotice::Shown)),
                ..ProfilePatch::default()
            },
        });
        let now = ardia_state::store::now_ms();
        host.dispatch(Action::PushToast {
            window: window.clone(),
            toast: Toast {
                id: crate::popovers::toast::next_toast_id(),
                kind: ToastKind::Info,
                message: message(name.as_deref()),
                action: Some(action),
                icon: Some(ICON.to_owned()),
                created_at: now,
                expires_at: None,
            },
        });
    }
}

pub fn answer(host: &dyn UiHost, command: &str) -> bool {
    if let Some(rest) = command.strip_prefix(KEEP_ACTION) {
        if let Some((extension, profile)) = parse(rest) {
            ardia_telemetry::counts::count(KEEP_COUNT);
            host.dispatch(Action::UpdateProfile {
                profile,
                patch: ProfilePatch {
                    hidden_tabs_notice: Some((extension, HiddenTabsNotice::Kept)),
                    ..ProfilePatch::default()
                },
            });
        }
        return true;
    }
    if let Some(rest) = command.strip_prefix(DISABLE_ACTION) {
        if let Some((id, profile)) = parse(rest) {
            ardia_telemetry::counts::count(DISABLE_COUNT);
            drop(host.settings_call(SettingsCall::SetExtensionEnabled {
                profile,
                id,
                enabled: false,
            }));
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_names_the_extension_and_points_at_show_hidden_tabs() {
        assert_eq!(
            message(Some("Simple Tab Groups")),
            "Access your hidden tabs\nAn extension, Simple Tab Groups, is hiding some of your tabs. You can still find them with Show Hidden Tabs in the command bar."
        );
        assert_eq!(
            message(Some("  ")),
            "Access your hidden tabs\nAn extension is hiding some of your tabs. You can still find them with Show Hidden Tabs in the command bar."
        );
    }

    #[test]
    fn the_buttons_carry_the_extension_and_its_profile() {
        let action = format!(
            "{NOTICE_ACTION}{}",
            key("abc", &ProfileId::new("incognito-1@default"))
        );
        let buttons = buttons(&action).expect("a notice");
        assert_eq!(buttons[0].0, DISABLE_TITLE);
        assert_eq!(buttons[1].0, KEEP_TITLE);
        let rest = buttons[1].1.strip_prefix(KEEP_ACTION).expect("keep");
        assert_eq!(
            parse(rest),
            Some(("abc".to_owned(), ProfileId::new("incognito-1@default")))
        );
        assert!(parse("@default").is_none());
        assert!(super::buttons("busyTab:1").is_none());
    }
}

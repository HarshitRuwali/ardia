use super::*;
use ardia_state::platform::PlatformCapabilities;

pub(super) fn bind(
    platform: Platform,
    sources: &[ShortcutSource],
    map: &ShortcutMap,
    owners: &[(String, String)],
    cx: &App,
) -> Vec<KeyBinding> {
    let id = Command::CloseTab.id();
    if !PlatformCapabilities::for_os(platform).shortcut_closes_settings()
        || sources.iter().all(|source| source.id != id)
    {
        return Vec::new();
    }
    let Some(settings) = KeyBindingContextPredicate::parse(SETTINGS_CONTEXT).ok() else {
        return Vec::new();
    };
    let settings = Rc::new(settings);
    map.bindings(id)
        .iter()
        .flat_map(|shortcut| keystrokes_on(platform, shortcut, map.layer()))
        .filter(|keys| {
            !owners
                .iter()
                .any(|(owned, owner)| owned == keys && owner != id)
        })
        .filter_map(|keys| {
            let action = Box::new(CloseWhenReleased);
            KeyBinding::load(&keys, action, Some(Rc::clone(&settings)), false, None, cx).ok()
        })
        .collect()
}

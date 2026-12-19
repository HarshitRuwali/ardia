use ardia_state::Action;
use gpui::TestAppContext;

use super::support::Browser;
use super::usage_sharing::sharing_on;
use crate::host_data::ExtensionItem;
use crate::sidebar::{EmptyFieldButtons, empty_field_buttons};

fn extension(id: &str, pinned: bool) -> ExtensionItem {
    ExtensionItem {
        id: id.into(),
        name: id.into(),
        enabled: true,
        pinned,
        pinned_index: pinned.then_some(0),
        has_action: true,
        ..ExtensionItem::default()
    }
}

fn menus() -> EmptyFieldButtons {
    empty_field_buttons(ardia_state::shortcuts::Platform::current(), true)
}

fn toolbar_window(cx: &mut TestAppContext, extensions: Vec<ExtensionItem>) -> Browser {
    let browser = Browser::open_with(cx, |host| host.set_extensions(extensions));
    super::support::apply_settings_and_redraw(
        &browser,
        cx,
        ardia_state::settings::SettingsPatch::new()
            .set("addressBar", "toolbar")
            .set("commandBarPlacement", "field"),
    );
    browser
}

fn shown(browser: &Browser, cx: &mut TestAppContext, selector: &'static str) -> bool {
    browser.bounds(cx, selector).is_some()
}

#[gpui::test]
fn the_new_tab_toolbar_reaches_extensions_and_bookmarks_without_a_menu_bar(
    cx: &mut TestAppContext,
) {
    if !menus().extensions {
        return;
    }
    let sharing = sharing_on("new-tab-toolbar-menus");
    let browser = toolbar_window(cx, vec![extension("fixture", false)]);
    browser.new_tab(cx, "https://page.example/");
    browser.redraw(cx);
    assert!(shown(&browser, cx, "url-field"));
    for button in ["toolbar-bookmarks", "toolbar-extensions"] {
        assert!(
            !shown(&browser, cx, button),
            "a page keeps its own {button}"
        );
    }
    let tab = browser.new_tab(cx, "");
    browser.redraw(cx);
    assert!(!shown(&browser, cx, "url-field"));
    let reload = browser.bounds(cx, "toolbar-reload").expect("reload");
    let bar = browser.bounds(cx, "toolbar").expect("toolbar");
    let bookmarks = browser.bounds(cx, "toolbar-bookmarks").expect("bookmarks");
    let extensions = browser
        .bounds(cx, "toolbar-extensions")
        .expect("extensions");
    assert!(reload.right() < bookmarks.left());
    assert!(bookmarks.right() <= extensions.left());
    assert!(extensions.right() <= bar.right());
    let _ = sharing.taken();
    browser.click(cx, "toolbar-extensions");
    assert_eq!(sharing.take_one("empty_tab_toolbar_extension_presses"), 1);
    for row in ["menu-manage", "menu-add", "menu-extension:fixture"] {
        assert!(shown(&browser, cx, row), "{row} is listed");
    }
    browser.click(cx, "menu-extension:fixture");
    assert!(
        browser
            .host
            .calls()
            .contains(&crate::mock::HostCall::Extension {
                tab,
                extension: "fixture".into(),
            })
    );
    browser.redraw(cx);
    assert!(!shown(&browser, cx, "menu-manage"));
    browser.click(cx, "toolbar-bookmarks");
    assert_eq!(sharing.take_one("empty_tab_toolbar_bookmarks_opens"), 1);
    assert_eq!(sharing.take_one("empty_tab_sidebar_bookmarks_opens"), 0);
    let page = browser
        .state()
        .active_tab(browser.window.as_str())
        .and_then(|tab| crate::pages::InternalPage::of(&tab.url))
        .map(|page| page.kind());
    assert_eq!(page, Some(crate::pages::PageKind::Bookmarks));
}

#[gpui::test]
fn every_new_tab_address_gets_the_toolbar_menus_and_show_bookmarks_gates_its_button(
    cx: &mut TestAppContext,
) {
    let menus = menus();
    let browser = toolbar_window(cx, Vec::new());
    for url in ["", ardia_state::tabs::NEW_TAB_ADDRESS, "chrome://newtab/"] {
        browser.new_tab(cx, url);
        browser.redraw(cx);
        assert_eq!(
            shown(&browser, cx, "toolbar-bookmarks"),
            menus.bookmarks,
            "{url:?}"
        );
        assert_eq!(
            shown(&browser, cx, "toolbar-extensions"),
            menus.extensions,
            "{url:?}"
        );
    }
    browser.act(
        cx,
        Action::UpdateSettings {
            patch: ardia_state::settings::SettingsPatch::new().set("showBookmarks", false),
            from_sync: false,
        },
    );
    browser.redraw(cx);
    assert!(!shown(&browser, cx, "toolbar-bookmarks"));
    assert_eq!(shown(&browser, cx, "toolbar-extensions"), menus.extensions);
}

#[gpui::test]
fn the_new_tab_toolbar_menus_never_push_a_pinned_extension_off(cx: &mut TestAppContext) {
    let browser = toolbar_window(cx, vec![extension("fixture", true)]);
    for width in [ardia_theme::layout::MIN_WINDOW_WIDTH, 900.0, 1400.0] {
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(width), gpui::px(600.0)),
        );
        browser.new_tab(cx, "");
        browser.redraw(cx);
        assert!(
            shown(&browser, cx, "toolbar-action:fixture"),
            "the pinned extension stays at {width} pt"
        );
        if width < 900.0 {
            continue;
        }
        for button in ["toolbar-extensions", "toolbar-bookmarks"] {
            assert_eq!(
                shown(&browser, cx, button),
                menus().extensions,
                "{button} at {width} pt"
            );
        }
        assert!(shown(&browser, cx, "toolbar-back"), "{width} pt");
    }
}

#[gpui::test]
fn the_command_panel_anchor_plans_the_private_toolbars_new_tab_menus_beside_an_update(
    cx: &mut TestAppContext,
) {
    if !menus().extensions {
        return;
    }
    let _linux = super::support::DrawnPlatform::on(cx, ardia_state::platform::Platform::Linux);
    let browser = Browser::open_kind(cx, ardia_state::windows::WindowKind::Incognito, |_| {});
    super::support::apply_settings_and_redraw(
        &browser,
        cx,
        ardia_state::settings::SettingsPatch::new()
            .set("addressBar", "toolbar")
            .set("commandBarPlacement", "field")
            .set("windowButtons", "native"),
    );
    browser.new_tab(cx, "");
    browser.toggle_sidebar(cx);
    let measure = |cx: &mut TestAppContext, update: Option<crate::host::PendingUpdate>| {
        browser.host.set_pending_update(update);
        browser.redraw(cx);
        let drawn = ["toolbar-bookmarks", "toolbar-extensions"]
            .into_iter()
            .filter(|button| shown(&browser, cx, button))
            .count();
        let updated = shown(&browser, cx, "update-button");
        let (anchor_right, radius, gap) = browser.view(cx, |view| {
            let state = browser.state();
            let window = state.window(browser.window.as_str()).expect("window");
            let tab = state.tab(browser.active().as_str()).cloned().expect("tab");
            let layout = view.layout.as_ref().expect("layout");
            let sections = std::rc::Rc::new(crate::sidebar::model::Sections::default());
            let c = crate::window::chrome::Chrome {
                memo: Default::default(),
                drag_source: Default::default(),
                state: &state,
                window,
                active: Some(&tab),
                look: &view.look,
                p: &view.look.p,
                layout,
                emit: &view.emit,
                host: &view.host,
                ui: &view.ui,
                rename_input: &view.rename_input,
                sections: &sections,
                toast_focus: None,
            };
            let anchor = crate::omnibox::view::url_anchor(&c);
            let gap = layout.card.x + layout.card.w - anchor.left - anchor.width;
            (anchor.left + anchor.width, layout.frame.radius, gap)
        });
        (drawn, updated, anchor_right, radius, gap)
    };
    let field_right = |items, radius| {
        crate::content::toolbar::trailing_layout(
            ardia_theme::layout::toolbar::row(false),
            items,
            radius,
        )
        .field_right
    };
    for sidebar_button in [true, false] {
        super::support::apply_settings_and_redraw(
            &browser,
            cx,
            ardia_state::settings::SettingsPatch::new().set("showSidebarButton", sidebar_button),
        );
        let mut squeezed = 0;
        let mut corner = None;
        for width in (500..=1000).step_by(2) {
            let width = width as f32;
            cx.simulate_window_resize(
                browser.handle.into(),
                gpui::size(gpui::px(width), gpui::px(600.0)),
            );
            let case = format!("{width} pt, sidebar button {sidebar_button}");
            let (alone, _, alone_right, radius, alone_gap) = measure(cx, None);
            let (beside, updated, beside_right, _, beside_gap) =
                measure(cx, Some(crate::host::PendingUpdate::ready("0.2.60")));
            let moved = beside_right - alone_right;
            let dropped = field_right(alone, radius) - field_right(beside, radius);
            assert!(
                (moved - dropped).abs() < 0.5,
                "{case}: the toolbar drew {alone} then {beside} menus beside the update, the anchor moved {moved}"
            );
            for (gap, drawn) in [(alone_gap, alone), (beside_gap, beside)] {
                let room = gap - field_right(drawn, radius);
                let corner = *corner.get_or_insert(room);
                assert!(
                    (room - corner).abs() < 0.5,
                    "{case}: the anchor leaves {room} beside the toolbar's {drawn} menus, not {corner}"
                );
            }
            squeezed += usize::from(updated && beside < alone);
        }
        assert!(
            squeezed > 0,
            "sidebar button {sidebar_button}: some width drops a menu for the update"
        );
    }
}

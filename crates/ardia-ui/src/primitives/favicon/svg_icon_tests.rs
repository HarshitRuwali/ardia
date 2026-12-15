use std::sync::Arc;

use base64::Engine as _;
use gpui::{Image, ImageFormat};

use super::super::{flat_svg_tree, ink_rgba};
use super::*;

const DOT: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><circle cx='8' cy='8' r='7' fill='#e33'/></svg>";

fn svg_uri(svg: &str) -> String {
    format!(
        "data:image/svg+xml,{}",
        svg.replace('<', "%3C")
            .replace('>', "%3E")
            .replace('#', "%23")
    )
}

fn svg_icon_pixels(image: &Image) -> resvg::tiny_skia::Pixmap {
    assert_eq!(image.format, ImageFormat::Svg);
    let tree = usvg::Tree::from_data(&image.bytes, &usvg::Options::default())
        .expect("the boxed svg parses");
    assert_eq!(
        (tree.size().width(), tree.size().height()),
        (SVG_ICON_SIDE as f32, SVG_ICON_SIDE as f32)
    );
    let mut pixmap = resvg::tiny_skia::Pixmap::new(SVG_ICON_SIDE, SVG_ICON_SIDE).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    pixmap
}

fn base64_svg(svg: &str) -> String {
    format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(svg)
    )
}

#[test]
fn an_svg_icon_stays_vector_and_fills_a_fixed_box_whatever_its_own_size() {
    let wide = "<?xml version='1.0' encoding='UTF-8'?>\n<!-- group icon -->\n<svg xmlns='http://www.w3.org/2000/svg' width='4000' height='2000'><rect width='4000' height='2000' fill='#e33'/></svg>";
    let image = svg_icon_of_data_uri(&base64_svg(wide)).expect("an svg icon");
    let pixels = svg_icon_pixels(&image);
    let at = |x: u32, y: u32| pixels.pixel(x, y).unwrap();
    let center = at(SVG_ICON_SIDE / 2, SVG_ICON_SIDE / 2);
    assert!(
        center.red() > 200 && center.green() < 90 && center.alpha() == 255,
        "{center:?}"
    );
    assert_eq!(
        at(SVG_ICON_SIDE / 2, 2).alpha(),
        0,
        "letterboxed, not stretched"
    );
    let square = svg_icon_of_data_uri(&svg_uri(SVG)).expect("a percent-encoded svg icon");
    assert!(svg_icon_pixels(&square).pixel(32, 32).unwrap().alpha() == 255);
}

#[test]
fn svg_icons_that_are_not_svg_too_big_or_unsafe_are_refused() {
    assert!(svg_icon_of_data_uri(DOT).is_none());
    assert!(svg_icon_of_data_uri("https://example.com/icon.svg").is_none());
    assert!(
        svg_icon_of_data_uri(&base64_svg("<svg xmlns='http://www.w3.org/2000/svg'><rect"))
            .is_none()
    );
    let refused = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><foreignObject width='16' height='16'/></svg>";
    assert!(svg_icon_of_data_uri(&base64_svg(refused)).is_none());
    let padding = "x".repeat(MAX_SVG_ICON_BYTES);
    let oversized = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><desc>{padding}</desc><rect width='16' height='16'/></svg>"
    );
    assert!(svg_icon_of_data_uri(&base64_svg(&oversized)).is_none());
    let just_fits = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><desc>{}</desc><rect width='16' height='16'/></svg>",
        &padding[..MAX_SVG_ICON_BYTES - 200]
    );
    assert!(svg_icon_of_data_uri(&base64_svg(&just_fits)).is_some());
}

#[test]
fn an_svg_icon_decodes_once_per_distinct_value() {
    let uri = base64_svg(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 8 8'><rect width='8' height='7' fill='#123'/></svg>",
    );
    let decodes = std::cell::Cell::new(0);
    let first = cached_svg_icon(&uri, |drawn| {
        assert!(drawn);
        decodes.set(decodes.get() + 1);
    })
    .expect("drawn");
    let second = cached_svg_icon(&uri, |_| decodes.set(decodes.get() + 1)).expect("cached");
    assert!(Arc::ptr_eq(&first, &second));
    let bad = base64_svg("<svg");
    let refusals = std::cell::Cell::new(0);
    for _ in 0..3 {
        assert!(
            cached_svg_icon(&bad, |drawn| {
                assert!(!drawn);
                refusals.set(refusals.get() + 1);
            })
            .is_none()
        );
    }
    assert_eq!((decodes.get(), refusals.get()), (1, 1));
}

const MAIN_SQUARES: &str = "<svg width=\"128\" height=\"128\" xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\"><g fill=\"context-fill\" fill-opacity=\"context-fill-opacity\"><rect height=\"32\" width=\"32\"/><rect height=\"32\" width=\"32\" x=\"96\" y=\"96\"/></g><rect height=\"32\" width=\"32\" x=\"48\" y=\"48\" fill=\"#e33\"/></svg>";

fn appearance_icon_ink(appearance: gpui::WindowAppearance) -> gpui::Hsla {
    let state = ardia_state::BrowserState::from_session(
        ardia_state::persistence::session::SessionData::fresh(
            ardia_state::persistence::session::LoadOptions::default(),
        ),
        0,
    );
    crate::look::Look::new(&state, "missing", appearance).p.icon
}

fn drawn_rgba(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let pixel = svg_icon_pixels(image).pixel(x, y).unwrap().demultiply();
    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3)
}

#[test]
fn context_paint_takes_the_toolbar_icon_colour_of_each_appearance() {
    let icon = svg_icon_of_data_uri(&base64_svg(MAIN_SQUARES)).expect("an svg icon");
    let light = appearance_icon_ink(gpui::WindowAppearance::Light);
    let dark = appearance_icon_ink(gpui::WindowAppearance::Dark);
    assert_ne!(ink_rgba(light), ink_rgba(dark));
    let mut drawn = Vec::new();
    for ink in [light, dark] {
        let inked = inked_svg_icon(&icon, ink);
        let svg = std::str::from_utf8(&inked.bytes).unwrap();
        assert!(!svg.contains("context-"), "{svg}");
        assert!(svg.contains("fill-opacity=\"1\""), "{svg}");
        let corner = drawn_rgba(&inked, 8, 8);
        assert!(
            close(corner, ink_rgba(ink)),
            "{corner:?} vs {:?}",
            ink_rgba(ink)
        );
        let group = drawn_rgba(&inked, 32, 32);
        assert!(close(group, [0xee, 0x33, 0x33, 255]), "{group:?}");
        assert!(Arc::ptr_eq(&inked, &inked_svg_icon(&icon, ink)));
        drawn.push(inked);
    }
    assert!(!Arc::ptr_eq(&drawn[0], &drawn[1]));
    assert_ne!(drawn_rgba(&drawn[0], 8, 8), drawn_rgba(&drawn[1], 8, 8));
}

#[test]
fn an_svg_without_context_paint_is_drawn_as_it_came() {
    let plain = svg_icon_of_data_uri(&base64_svg(SVG)).expect("an svg icon");
    let png = super::super::encoded_data_uri(DOT).expect("a png");
    for appearance in [gpui::WindowAppearance::Light, gpui::WindowAppearance::Dark] {
        let ink = appearance_icon_ink(appearance);
        assert!(Arc::ptr_eq(&inked_svg_icon(&plain, ink), &plain));
        assert!(Arc::ptr_eq(&inked_svg_icon(&png, ink), &png));
    }
    let untouched = "<svg><desc>context-fill context-stroke</desc><rect id=\"context-fill\" data-fill=\"context-fill\" class='fill:context-fillx'/></svg>";
    assert_eq!(ink_context_paint(untouched, "red", false), untouched);
    assert_eq!(
        ink_context_paint(
            "<rect fill = 'context-stroke' style=\"stroke: context-stroke;fill-opacity:context-fill-opacity\" stroke-opacity=\"context-stroke-opacity\"/>",
            "red",
            true
        ),
        "<rect fill = 'red' style=\"stroke: red;fill-opacity:1\" stroke-opacity=\"1\"/>"
    );
}

const STG_BUILT_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128" style="color-scheme: light dark;" fill="light-dark(#5b5b66,#fbfbfe)">
    <rect height="32" width="32" />
    <rect height="32" width="32" x="48" />
    <rect height="32" width="32" x="96" y="48" />
    <rect height="32" width="32" y="48" />
    <rect height="32" width="32" x="48" y="48" />
    <rect height="32" width="32" x="96" />
    <rect height="32" width="32" y="96" />
    <rect height="32" width="32" x="48" y="96" />
    <rect height="32" width="32" x="96" y="96" />
    <polygon points="16,128 128,16 128,128" fill="transparent" />
</svg>
"#;

#[test]
fn light_dark_paint_follows_the_toolbar_appearance() {
    let icon = svg_icon_of_data_uri(&base64_svg(STG_BUILT_ICON)).expect("an svg icon");
    for (appearance, square) in [
        (gpui::WindowAppearance::Light, [0x5b, 0x5b, 0x66, 255]),
        (gpui::WindowAppearance::Dark, [0xfb, 0xfb, 0xfe, 255]),
    ] {
        let inked = inked_svg_icon(&icon, appearance_icon_ink(appearance));
        let svg = std::str::from_utf8(&inked.bytes).unwrap();
        assert!(!svg.contains("light-dark"), "{svg}");
        let drawn = drawn_rgba(&inked, 8, 8);
        assert!(close(drawn, square), "{appearance:?}: {drawn:?}");
    }
}

#[test]
fn light_dark_is_resolved_only_as_a_fill_or_stroke_value() {
    let untouched = "<svg><desc>light-dark(#000,#fff)</desc><rect id=\"light-dark(a,b)\" data-fill=\"light-dark(red,blue)\" fill=\"light-dark(red)\" stroke=\"light-dark(red,blue,green)\"/></svg>";
    assert_eq!(ink_context_paint(untouched, "red", true), untouched);
    let painted = "<rect fill=\"light-dark(#5b5b66,#fbfbfe)\" style=\"stroke: light-dark( rgb(1, 2, 3) , rgba(4,5,6,0.5) );fill:light-dark(black,white)\" stroke='light-dark(navy, ivory)'/>";
    assert_eq!(
        ink_context_paint(painted, "red", false),
        "<rect fill=\"#5b5b66\" style=\"stroke: rgb(1, 2, 3);fill:black\" stroke='navy'/>"
    );
    assert_eq!(
        ink_context_paint(painted, "red", true),
        "<rect fill=\"#fbfbfe\" style=\"stroke: rgba(4,5,6,0.5);fill:white\" stroke='ivory'/>"
    );
    let plain = svg_icon_of_data_uri(&base64_svg(SVG)).expect("an svg icon");
    for appearance in [gpui::WindowAppearance::Light, gpui::WindowAppearance::Dark] {
        let ink = appearance_icon_ink(appearance);
        assert!(Arc::ptr_eq(&inked_svg_icon(&plain, ink), &plain));
    }
}

#[test]
fn the_boxed_and_inked_trees_that_render_pass_the_same_checks() {
    let sized = "<svg xmlns='http://www.w3.org/2000/svg' width='128' height='128' fill='light-dark(#5b5b66,#fbfbfe)'><rect width='64' height='64' fill='context-fill'/></svg>";
    let icon = svg_icon_of_data_uri(&base64_svg(sized)).expect("an icon with its own size");
    let boxed = std::str::from_utf8(&icon.bytes).unwrap();
    assert!(boxed.contains("overflow=\"visible\""), "{boxed}");
    for appearance in [gpui::WindowAppearance::Light, gpui::WindowAppearance::Dark] {
        let inked = inked_svg_icon(&icon, appearance_icon_ink(appearance));
        assert!(!Arc::ptr_eq(&inked, &icon));
        assert!(flat_svg_tree(&inked.bytes).is_some());
    }
    let clipped = "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16' overflow='hidden'><rect width='16' height='16'/></svg>";
    assert!(svg_icon_of_data_uri(&base64_svg(clipped)).is_none());
}

#[test]
fn paint_words_are_found_however_they_interleave() {
    let mixed = "<g fill=\"context-fill\" stroke=\"light-dark(red,blue)\"><desc>context- light-dark( context-x</desc><rect fill='light-dark(navy,ivory)' stroke='context-stroke'/></g>";
    assert_eq!(
        ink_context_paint(mixed, "ink", false),
        "<g fill=\"ink\" stroke=\"red\"><desc>context- light-dark( context-x</desc><rect fill='navy' stroke='ink'/></g>"
    );
    let words = "context- ".repeat(4096);
    assert_eq!(ink_context_paint(&words, "ink", true), words);
}

#[test]
fn an_svg_with_css_variables_is_refused_so_the_checked_tree_is_the_drawn_one() {
    let hidden = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><g display='var(--x, none)' opacity='0.5'><path d='M0 0h16v16H0z' stroke='#000' stroke-dasharray='1 1'/></g><rect width='8' height='8'/></svg>";
    assert!(svg_icon_of_data_uri(&base64_svg(hidden)).is_none());
    for spelling in ["VAR", "Var", "vAr"] {
        let shouted = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><rect width='16' height='16' fill='{spelling}(--x, red)'/></svg>"
        );
        assert!(
            svg_icon_of_data_uri(&base64_svg(&shouted)).is_none(),
            "{spelling}"
        );
    }
    assert!(svg_icon_of_data_uri(&base64_svg(SVG)).is_some());
}

#[test]
fn an_unclosed_light_dark_is_left_alone_after_a_bounded_look() {
    let unclosed = format!("<rect style=\"{}\"/>", " fill:light-dark(a".repeat(64));
    assert_eq!(ink_context_paint(&unclosed, "ink", false), unclosed);
    let long_args = format!("<rect fill=\"light-dark({}, blue)\"/>", "r".repeat(300));
    assert_eq!(ink_context_paint(&long_args, "ink", false), long_args);
    assert_eq!(
        ink_context_paint("<rect fill=\"light-dark(red, blue)\"/>", "ink", true),
        "<rect fill=\"blue\"/>"
    );
}

#[test]
fn an_svg_whose_drawing_would_differ_from_what_was_checked_is_refused() {
    let svg = |inner: &str, root: &str| {
        format!("<svg xmlns='http://www.w3.org/2000/svg' {root}>{inner}</svg>")
    };
    let square = "<rect width='8' height='8' fill='#e33'/>";
    for refused in [
        svg(square, "width='8' height='8' x='8' y='8'"),
        svg(square, "width='50%' height='50%' viewBox='0 0 8 8'"),
        svg(
            "<rect width='8' height='8' fill='context-&#102;ill'/>",
            "viewBox='0 0 8 8'",
        ),
        svg(
            "<style>svg > rect{fill:red}svg svg > rect{fill:blue}</style><rect width='8' height='8'/>",
            "viewBox='0 0 8 8'",
        ),
        svg(
            "<rect width='8' height='8' display='v&#97;r(--x, none)'/>",
            "viewBox='0 0 8 8'",
        ),
        svg(
            "<rect width='8' height='8' fill='light-dark(light-dark(red, blue), green)'/>",
            "viewBox='0 0 8 8'",
        ),
        svg(
            "<defs><linearGradient id='g'><stop offset='0' stop-color='light-dark(red, blue)'/></linearGradient></defs><rect width='8' height='8' fill='url(#g)'/>",
            "viewBox='0 0 8 8'",
        ),
    ] {
        assert!(
            svg_icon_of_data_uri(&base64_svg(&refused)).is_none(),
            "{refused}"
        );
    }
    assert!(svg_icon_of_data_uri(&base64_svg(&svg(square, "width='8' height='8'"))).is_some());
    assert!(svg_icon_of_data_uri(&base64_svg(STG_BUILT_ICON)).is_some());
    assert!(svg_icon_of_data_uri(&base64_svg(MAIN_SQUARES)).is_some());
}

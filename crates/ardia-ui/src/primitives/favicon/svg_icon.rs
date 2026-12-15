use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use gpui::{Image, ImageFormat};

use super::{
    BoundedLru, MAX_DECODED_BYTES, MAX_SVG_NODES, data_uri_payload, flat_svg_tree, format_of,
    ink_rgba,
};

pub const MAX_SVG_ICON_BYTES: usize = 256 * 1024;
pub const SVG_ICON_SIDE: u32 = 64;
const SVG_ICONS_KEPT: usize = 256;
const CHECK_INK: &str = "#000";

fn boxed_svg(text: &str) -> Option<String> {
    let tree = flat_svg_tree(ink_context_paint(text, CHECK_INK, false).as_bytes())?;
    let size = tree.size();
    let (width, height) = (size.width(), size.height());
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return None;
    }
    let document = usvg::roxmltree::Document::parse_with_options(
        text,
        usvg::roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: MAX_SVG_NODES,
            ..usvg::roxmltree::ParsingOptions::default()
        },
    )
    .ok()?;
    let element = document.root_element();
    let placed_or_relative = ["x", "y"]
        .iter()
        .any(|name| element.attribute(*name).is_some())
        || ["width", "height"].iter().any(|name| {
            element
                .attribute(*name)
                .is_some_and(|value| value.contains('%'))
        });
    if placed_or_relative {
        return None;
    }
    let root = text.get(element.range())?;
    let root = if element.attribute("overflow").is_some() {
        root.to_owned()
    } else {
        let name_ends = root
            .char_indices()
            .skip(1)
            .find(|(_, c)| c.is_ascii_whitespace() || matches!(c, '>' | '/'))
            .map(|(at, _)| at)?;
        format!(
            "{} overflow=\"visible\"{}",
            &root[..name_ends],
            &root[name_ends..]
        )
    };
    let side = SVG_ICON_SIDE;
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"{side}\" viewBox=\"0 0 {width} {height}\">{root}</svg>"
    ))
}

fn draws_in_every_appearance(boxed: &str) -> bool {
    [false, true].into_iter().all(|dark| {
        let inked = ink_context_paint(boxed, CHECK_INK, dark);
        let lower = inked.to_ascii_lowercase();
        let unresolved = [LIGHT_DARK, "context-fill", "context-stroke"]
            .iter()
            .any(|word| lower.contains(word));
        !unresolved && flat_svg_tree(inked.as_bytes()).is_some()
    })
}

pub fn svg_icon_of_data_uri(uri: &str) -> Option<Arc<Image>> {
    if uri.len() > MAX_SVG_ICON_BYTES * 2 {
        return None;
    }
    let (meta, payload) = uri.strip_prefix("data:")?.split_once(',')?;
    if format_of(meta.split(';').next()?)? != ImageFormat::Svg {
        return None;
    }
    let bytes = data_uri_payload(meta, payload)?;
    if bytes.len() > MAX_SVG_ICON_BYTES {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lower = text.to_ascii_lowercase();
    if lower.contains("var(") || lower.contains("<style") || text.contains("&#") {
        return None;
    }
    let boxed = boxed_svg(text).filter(|boxed| draws_in_every_appearance(boxed))?;
    Some(Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        boxed.into_bytes(),
    )))
}

fn decoded_entry_bytes(decoded: &Option<Arc<Image>>) -> usize {
    std::mem::size_of::<u64>()
        + std::mem::size_of::<Option<Arc<Image>>>()
        + decoded.as_ref().map_or(0, |image| image.bytes().len())
}

fn svg_icons() -> &'static parking_lot::Mutex<BoundedLru<u64, Option<Arc<Image>>>> {
    static DECODED_SVG_ICONS: std::sync::OnceLock<
        parking_lot::Mutex<BoundedLru<u64, Option<Arc<Image>>>>,
    > = std::sync::OnceLock::new();
    DECODED_SVG_ICONS.get_or_init(|| {
        parking_lot::Mutex::new(BoundedLru::with_max_bytes(
            SVG_ICONS_KEPT,
            MAX_DECODED_BYTES,
        ))
    })
}

pub fn cached_svg_icon(uri: &str, on_decode: impl FnOnce(bool)) -> Option<Arc<Image>> {
    let mut hasher = DefaultHasher::new();
    uri.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(found) = svg_icons().lock().get(&key) {
        return found.clone();
    }
    let decoded = svg_icon_of_data_uri(uri);
    on_decode(decoded.is_some());
    let bytes = decoded_entry_bytes(&decoded);
    svg_icons().lock().insert_sized(key, decoded.clone(), bytes);
    decoded
}

const CONTEXT_WORD: &str = "context-";
const LIGHT_DARK: &str = "light-dark(";

const CONTEXT_PAINTS: [(&str, [&str; 2], bool); 4] = [
    (
        "context-fill-opacity",
        ["fill-opacity", "stroke-opacity"],
        true,
    ),
    (
        "context-stroke-opacity",
        ["fill-opacity", "stroke-opacity"],
        true,
    ),
    ("context-fill", ["fill", "stroke"], false),
    ("context-stroke", ["fill", "stroke"], false),
];

fn ends_value(after: &str) -> bool {
    after
        .chars()
        .next()
        .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}

fn value_of_property(before: &str, name: &str) -> bool {
    let before = before.trim_end_matches(|c: char| c.is_ascii_whitespace());
    let named = match before.strip_suffix(['"', '\'']) {
        Some(quoted) => quoted
            .trim_end_matches(|c: char| c.is_ascii_whitespace())
            .strip_suffix('='),
        None => before.strip_suffix(':'),
    };
    let Some(named) = named else {
        return false;
    };
    let Some(head) = named
        .trim_end_matches(|c: char| c.is_ascii_whitespace())
        .strip_suffix(name)
    else {
        return false;
    };
    head.chars()
        .next_back()
        .is_none_or(|c| c.is_ascii_whitespace() || matches!(c, '"' | '\'' | ';' | '{'))
}

const MAX_LIGHT_DARK_ARGS: usize = 256;

fn light_dark_choices(args: &str) -> Option<(&str, &str, usize)> {
    let mut depth = 0usize;
    let mut comma = None;
    for (at, c) in args.char_indices().take(MAX_LIGHT_DARK_ARGS) {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                let comma = comma?;
                let light = args[..comma].trim();
                let dark = args[comma + 1..at].trim();
                return (!light.is_empty() && !dark.is_empty()).then_some((light, dark, at + 1));
            }
            ')' => depth -= 1,
            ',' if depth == 0 => {
                if comma.replace(at).is_some() {
                    return None;
                }
            }
            '"' | '\'' | '<' | '>' | ';' | '{' | '}' => return None,
            _ => {}
        }
    }
    None
}

fn paint_at<'a>(svg: &'a str, at: usize, ink: &'a str, dark: bool) -> Option<(usize, &'a str)> {
    let tail = &svg[at..];
    if let Some(args) = tail.strip_prefix(LIGHT_DARK) {
        if !["fill", "stroke"]
            .iter()
            .any(|name| value_of_property(&svg[..at], name))
        {
            return None;
        }
        let (light, dark_choice, used) = light_dark_choices(args)?;
        return Some((
            LIGHT_DARK.len() + used,
            if dark { dark_choice } else { light },
        ));
    }
    let (value, names, opacity) = CONTEXT_PAINTS
        .iter()
        .find(|(value, _, _)| tail.starts_with(value) && ends_value(&tail[value.len()..]))?;
    names
        .iter()
        .any(|name| value_of_property(&svg[..at], name))
        .then_some((value.len(), if *opacity { "1" } else { ink }))
}

struct NextWord<'a> {
    svg: &'a str,
    word: &'static str,
    at: usize,
}

impl<'a> NextWord<'a> {
    fn new(svg: &'a str, word: &'static str) -> Self {
        let mut next = Self { svg, word, at: 0 };
        next.at = next.find_from(0);
        next
    }

    fn find_from(&self, from: usize) -> usize {
        self.svg[from..]
            .find(self.word)
            .map_or(usize::MAX, |found| from + found)
    }

    fn from(&mut self, from: usize) -> usize {
        if self.at < from {
            self.at = self.find_from(from);
        }
        self.at
    }
}

pub fn ink_context_paint(svg: &str, ink: &str, dark: bool) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut context = NextWord::new(svg, CONTEXT_WORD);
    let mut light_dark = NextWord::new(svg, LIGHT_DARK);
    let mut copied = 0;
    let mut from = 0;
    loop {
        let at = context.from(from).min(light_dark.from(from));
        if at == usize::MAX {
            break;
        }
        from = at + 1;
        let Some((used, paint)) = paint_at(svg, at, ink, dark) else {
            continue;
        };
        out.push_str(&svg[copied..at]);
        out.push_str(paint);
        copied = at + used;
        from = copied;
    }
    out.push_str(&svg[copied..]);
    out
}

fn ink_is_on_dark(ink: gpui::Hsla) -> bool {
    let rgba = ink.to_rgb();
    ardia_theme::RgbaColor::new(rgba.r, rgba.g, rgba.b, 1.0).is_light()
}

fn svg_ink(color: gpui::Hsla) -> String {
    let [r, g, b, a] = ink_rgba(color);
    format!("rgba({r},{g},{b},{:.3})", f32::from(a) / 255.0)
}

type InkedSvgIcons = BoundedLru<(u64, [u8; 4]), Option<Arc<Image>>>;

fn inked_svg_icons() -> &'static parking_lot::Mutex<InkedSvgIcons> {
    static INKED_SVG_ICONS: std::sync::OnceLock<parking_lot::Mutex<InkedSvgIcons>> =
        std::sync::OnceLock::new();
    INKED_SVG_ICONS.get_or_init(|| {
        parking_lot::Mutex::new(BoundedLru::with_max_bytes(
            SVG_ICONS_KEPT,
            MAX_DECODED_BYTES,
        ))
    })
}

pub fn inked_svg_icon(image: &Arc<Image>, ink: gpui::Hsla) -> Arc<Image> {
    if image.format != ImageFormat::Svg {
        return Arc::clone(image);
    }
    let key = (image.id, ink_rgba(ink));
    if let Some(found) = inked_svg_icons().lock().get(&key) {
        return found.clone().unwrap_or_else(|| Arc::clone(image));
    }
    let inked = std::str::from_utf8(&image.bytes)
        .ok()
        .filter(|svg| svg.contains(CONTEXT_WORD) || svg.contains(LIGHT_DARK))
        .map(|svg| ink_context_paint(svg, &svg_ink(ink), ink_is_on_dark(ink)))
        .filter(|inked| inked.as_bytes() != image.bytes.as_slice())
        .filter(|inked| flat_svg_tree(inked.as_bytes()).is_some())
        .map(|inked| Arc::new(Image::from_bytes(ImageFormat::Svg, inked.into_bytes())));
    let bytes =
        std::mem::size_of::<(u64, [u8; 4])>() + inked.as_ref().map_or(0, |inked| inked.bytes.len());
    inked_svg_icons()
        .lock()
        .insert_sized(key, inked.clone(), bytes);
    inked.unwrap_or_else(|| Arc::clone(image))
}

#[cfg(test)]
#[path = "svg_icon_tests.rs"]
mod tests;

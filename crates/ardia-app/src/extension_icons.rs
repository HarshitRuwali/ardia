use std::sync::Arc;

use ardia_ui::primitives::favicon::encoded_data_uri;
use ardia_ui::primitives::favicon::svg_icon::cached_svg_icon;

pub(crate) fn image_of(url: &str) -> Option<Arc<gpui::Image>> {
    url.starts_with("data:")
        .then(|| encoded_data_uri(url))
        .flatten()
}

pub(crate) fn svg_icon_of(url: &str) -> Option<Arc<gpui::Image>> {
    if url.is_empty() {
        return None;
    }
    cached_svg_icon(url, |drawn| {
        ardia_telemetry::counts::count(if drawn {
            "extension_svg_icons_drawn"
        } else {
            "extension_svg_icons_refused"
        });
    })
}

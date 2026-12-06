use std::fmt::Write as _;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use super::{Bundle, Widget};
use crate::render::{escape_attr, escape_text, section_heading};

pub(crate) fn render(widget: &Widget, bundle: &Bundle) -> String {
    let id = escape_attr(&widget.id);
    let asset_base = format!("/{}/{}/", widget.output_path(), bundle.hash);
    let entry = asset_url(&asset_base, &widget.entry);
    let wasm = bundle
        .wasm
        .as_deref()
        .map_or_else(String::new, |wasm| asset_url(&asset_base, wasm));
    let mode = widget.mount_mode.as_str();
    let requires = widget
        .requires
        .iter()
        .map(|r| r.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let heading = section_heading(
        widget.eyebrow.as_deref(),
        widget.heading.as_deref().unwrap_or(""),
        widget.intro.as_deref().unwrap_or(""),
    );
    let css = [
        ("aspect-ratio", &widget.aspect_ratio),
        ("min-height", &widget.min_height),
    ]
    .into_iter()
    .filter_map(|(property, value)| value.as_ref().map(|value| format!("{property}:{value};")))
    .collect::<String>();
    let style = if css.is_empty() {
        String::new()
    } else {
        format!(" style=\"{}\"", escape_attr(&css))
    };
    let mut html = format!(
        "<section id=\"{id}\" class=\"pp-section pp-widget-section\">{heading}\
         <div class=\"pp-widget\" data-plinth-widget data-widget-id=\"{id}\" \
         data-widget-entry=\"{entry}\" data-widget-wasm=\"{wasm}\" data-widget-asset-base=\"{asset_base}\" \
         data-widget-mount-mode=\"{mode}\" data-widget-requires=\"{requires}\"{style}>\
         <div class=\"pp-widget-fallback\">"
    );
    if let Some(src) = &widget.poster_src {
        html.push_str("<picture>");
        if let Some(src) = &widget.poster_mobile_src {
            let _ = write!(
                html,
                "<source media=\"(max-width: 640px)\" srcset=\"{}\">",
                escape_attr(src)
            );
        }
        let _ = write!(
            html,
            "<img src=\"{}\" alt=\"{}\"></picture>",
            escape_attr(src),
            escape_attr(widget.poster_alt.as_deref().unwrap_or(""))
        );
    }
    if let Some(fallback) = &widget.fallback_html {
        html.push_str(fallback);
    }
    let label = escape_text(
        widget
            .cta_label
            .as_deref()
            .unwrap_or("Launch interactive view"),
    );
    // JSON has no \! escape; escape the exclamation mark as a Unicode code point instead.
    let props = serde_json::to_string(&widget.props)
        .expect("JSON values are serializable")
        .replace("</", "<\\/")
        .replace("<!--", "<\\u0021--")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    let _ = write!(
        html,
        "<button type=\"button\" class=\"pp-widget-launch\" disabled>{label}</button>\
         <noscript><p class=\"pp-widget-status\">JavaScript is required to launch the interactive view.</p></noscript>\
         <p class=\"pp-widget-status\" role=\"status\" aria-live=\"polite\" hidden></p></div>\
         <div class=\"pp-widget-stage\" hidden></div>\
         <script type=\"application/json\" class=\"pp-widget-props\">{props}</script></div>"
    );
    if let Some(caption) = &widget.caption {
        let _ = write!(
            html,
            "<p class=\"pp-widget-caption\">{}</p>",
            escape_text(caption)
        );
    }
    html.push_str("</section>");
    html
}

fn asset_url(base: &str, path: &str) -> String {
    const PATH: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'/')
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    format!("{base}{}", utf8_percent_encode(path, PATH))
}

use super::{FeatureCardStyle, FeatureGrid};
use crate::render::{escape_attr, escape_text, id_attr, section_heading};

/// Render a [`FeatureGrid`] into an HTML string.
///
/// Template: `<section class="features">` →
/// `<div class="features-grid">` →
/// `<div class="feature-card">` (with optional `highlight` class) per entry.
/// Each card title is an `<h2>` so a feature grid can follow the page heading
/// without skipping a heading level when it has no section title of its own.
pub fn render_feature_grid(grid: &FeatureGrid) -> String {
    let editorial = grid.card_style == FeatureCardStyle::Editorial;
    let grid_class = if editorial {
        " features--editorial"
    } else {
        ""
    };
    let columns = grid.columns.map_or_else(String::new, |columns| {
        format!(" style=\"--pp-feature-columns:{columns}\"")
    });
    let fixed = if grid.columns.is_some() {
        " features-grid--fixed"
    } else {
        ""
    };
    let level = if grid.heading.is_some() { "h3" } else { "h2" };
    let heading = grid.heading.as_ref().map_or_else(String::new, |heading| {
        section_heading(grid.eyebrow.as_deref(), heading, &grid.intro)
    });
    let cards = grid
        .features
        .iter()
        .enumerate()
        .map(|(index, feature)| {
            let class = if feature.highlight {
                "feature-card tartan-surface tartan-flow highlight"
            } else {
                "feature-card tartan-surface tartan-flow"
            };
            let action = feature.action.as_ref().map_or_else(String::new, |action| {
                let href = escape_attr(&action.href);
                let label = escape_text(&action.label);
                if editorial {
                    format!("<a class=\"pp-editorial-link\" href=\"{href}\">{label} <span aria-hidden=\"true\">→</span></a>")
                } else {
                    let style = if action.primary { "btn-primary" } else { "btn-secondary" };
                    format!("<div class=\"tartan-action-group\"><a class=\"btn {style}\" href=\"{href}\"><span>{label}</span></a></div>")
                }
            });
            let index = if grid.show_index.unwrap_or(!editorial) {
                let visible = if grid.show_index == Some(true) { " feature-index--visible" } else { "" };
                format!("<span class=\"feature-index{visible}\" aria-hidden=\"true\">{:02}</span>", index + 1)
            } else {
                String::new()
            };
            let eyebrow = feature.eyebrow.as_deref().map_or_else(String::new, |text| {
                format!("<p class=\"feature-eyebrow\">{}</p>", escape_text(text))
            });
            format!(
                "<div{} class=\"{class}\">{index}{eyebrow}<{level}>{}</{level}><p>{}</p>{action}</div>",
                id_attr(feature.id.as_deref()),
                escape_text(&feature.title),
                escape_text(&feature.description)
            )
        })
        .collect::<String>();
    format!(
        "<section{} class=\"features{grid_class}\">{heading}<div class=\"features-grid tartan-responsive-grid{fixed}\"{columns}>{cards}</div></section>",
        id_attr(grid.id.as_deref()),
    )
}

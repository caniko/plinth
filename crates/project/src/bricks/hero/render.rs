use super::{Hero, HeroFrame, HeroLayout, SecondaryCtaStyle};
use crate::render::{escape_attr, escape_text, external_attrs, render_inline_text};

/// Render a [`Hero`] into an HTML string.
///
/// Template: `<section class="hero">` → optional `<img class="hero-logo">` →
/// `<h1>` → `<p class="tagline">` → `<p class="subtitle">` →
/// optional `<p class="hero-byline">` → `<div class="hero-actions">`
/// with `<a class="btn btn-primary|secondary">` buttons.
pub fn render_hero(hero: &Hero, person: Option<&plinth_person::PersonReference>) -> String {
    let editorial = hero.layout == HeroLayout::Editorial;
    let eyebrow = hero.eyebrow.as_ref().map_or_else(String::new, |text| {
        format!("<p class=\"hero-eyebrow\">{}</p>", escape_text(text),)
    });
    let note = hero.note.as_ref().map_or_else(String::new, |text| {
        format!("<p class=\"hero-note\">{}</p>", escape_text(text),)
    });
    let preview = hero.preview_src.as_ref().filter(|_| !editorial).map_or_else(String::new, |src| {
        // First matching <source> wins, so reduced motion goes before mobile.
        let still = hero.preview_still.as_ref().map_or_else(String::new, |still| format!(
            "<source media=\"(prefers-reduced-motion: reduce)\" srcset=\"{}\">", escape_attr(still),
        ));
        let mobile = hero.preview_mobile_src.as_ref().map_or_else(String::new, |src| format!(
            "<source media=\"(max-width: 700px)\" srcset=\"{}\">", escape_attr(src),
        ));
        format!(
            "<picture class=\"hero-media\">{still}{mobile}<img class=\"hero-preview\" src=\"{}\" alt=\"{}\" fetchpriority=\"high\"></picture>",
            escape_attr(src),
            escape_attr(&hero.preview_alt),
        )
    });
    let modifier = if editorial {
        " hero--editorial"
    } else if hero.preview_src.is_some() {
        " hero--split"
    } else {
        ""
    };
    let logo = hero.logo_src.as_ref().map_or_else(String::new, |src| {
        format!(
            "<img src=\"{}\" alt=\"{} logo\" class=\"hero-logo\">",
            escape_attr(src),
            escape_attr(&hero.title)
        )
    });
    let ctas = hero
        .ctas
        .iter()
        .map(|cta| {
            let class = if cta.primary {
                "btn btn-primary"
            } else if hero.secondary_cta_style == SecondaryCtaStyle::Underline {
                "btn btn-underline"
            } else {
                "btn btn-secondary"
            };
            format!(
                "<a href=\"{}\" class=\"{}\">{}</a>",
                escape_attr(&cta.href),
                class,
                escape_text(&cta.label)
            )
        })
        .collect::<String>();
    let byline = person.map_or_else(String::new, |person| {
        format!(
            "<p class=\"hero-byline\">By <a href=\"{}\"{}>{}</a></p>",
            escape_attr(&person.url),
            external_attrs(&person.url),
            escape_text(&person.name)
        )
    });
    let subtitle = if hero.subtitle.trim().is_empty() || hero.subtitle.trim() == hero.tagline.trim()
    {
        String::new()
    } else {
        format!(
            "<p class=\"subtitle\">{}</p>",
            render_inline_text(&hero.subtitle)
        )
    };
    let title = if editorial {
        title_lines(&hero.title)
    } else {
        escape_text(&hero.title)
    };
    let copy = format!(
        "{eyebrow}{logo}<h1>{title}</h1><p class=\"tagline\">{}</p>{subtitle}{byline}<div class=\"hero-actions tartan-action-group\">{ctas}</div>{note}",
        render_inline_text(&hero.tagline),
    );
    if !hero.frames.is_empty() {
        let frames = render_frames(&hero.frames);
        format!(
            "<section class=\"hero{modifier} hero--frames\"><div class=\"pp-frames-inner\"><div class=\"hero-copy tartan-flow\">{copy}</div>{frames}</div></section>"
        )
    } else if editorial {
        let art = editorial_art(hero, "");
        format!(
            "<section class=\"hero{modifier}\">{art}<div class=\"pp-editorial-hero-inner\"><div class=\"hero-copy tartan-flow\">{copy}</div></div></section>"
        )
    } else {
        format!(
            "<section class=\"hero{modifier}\"><div class=\"hero-copy tartan-flow\">{copy}</div>{preview}</section>"
        )
    }
}

pub(crate) fn render_frames(frames: &[HeroFrame]) -> String {
    use std::fmt::Write as _;

    let mut html = String::from("<div data-plinth-frames>");
    for (index, frame) in frames.iter().enumerate() {
        let priority = if index == 0 {
            "fetchpriority=\"high\""
        } else {
            "loading=\"lazy\""
        };
        let src = escape_attr(&frame.src);
        let _ = write!(
            html,
            "<figure><a class=\"pp-frame-media\" href=\"{src}\"><img src=\"{src}\" alt=\"{}\" {priority}></a><figcaption><strong>{}</strong><p>{}</p>",
            escape_attr(&frame.alt),
            escape_text(&frame.label),
            escape_text(&frame.caption),
        );
        if let Some(action) = &frame.action {
            let _ = write!(
                html,
                "<a class=\"pp-frame-action\" href=\"{}\">{}</a>",
                escape_attr(&action.href),
                escape_text(&action.label),
            );
        }
        html.push_str("</figcaption></figure>");
    }
    html.push_str("</div>");
    html
}

pub(crate) fn title_lines(title: &str) -> String {
    escape_text(title)
        .replace("\r\n", "\n")
        .replace('\n', "<br>\n")
}

pub(crate) fn editorial_art(hero: &Hero, canvas: &str) -> String {
    let fallback = if let Some(src) = &hero.artwork_src {
        format!(
            "<img class=\"pp-orbital-fallback\" src=\"{}\" alt=\"\" decoding=\"async\" fetchpriority=\"high\">",
            escape_attr(src)
        )
    } else {
        use std::fmt::Write as _;
        let mut rings = String::new();
        for i in 0..9 {
            let _ = write!(
                rings,
                "<ellipse cx=\"260\" cy=\"260\" rx=\"{}\" ry=\"{}\" transform=\"rotate({} 260 260)\"/>",
                98 + 14 * i,
                47 + 6 * i,
                20 * i
            );
        }
        format!(
            "<svg class=\"pp-orbital-fallback\" viewBox=\"0 0 520 520\" fill=\"none\" xmlns=\"http://www.w3.org/2000/svg\">{rings}<circle class=\"pp-orbital-core\" cx=\"260\" cy=\"260\" r=\"5\"/><circle class=\"pp-orbital-body\" cx=\"358\" cy=\"260\" r=\"4\"/><circle class=\"pp-orbital-body\" cx=\"110\" cy=\"386\" r=\"4\"/></svg>"
        )
    };
    format!("<div class=\"pp-editorial-art\" aria-hidden=\"true\">{fallback}{canvas}</div>")
}

#[cfg(test)]
mod tests {
    use super::render_hero;
    use crate::bricks::hero::Hero;

    #[test]
    fn duplicate_tagline_is_not_rendered_twice() {
        let html = render_hero(
            &Hero {
                logo_src: None,
                title: "Example".into(),
                tagline: "Same copy".into(),
                subtitle: "Same copy".into(),
                person: None,
                ctas: Vec::new(),
                ..Hero::default()
            },
            None,
        );

        assert_eq!(html.matches("Same copy").count(), 1);
        assert!(!html.contains("class=\"subtitle\""));
    }

    #[test]
    fn inline_markup_is_rendered_without_allowing_raw_html() {
        let hero = Hero {
            logo_src: None,
            title: "Example".into(),
            tagline: "Use `ignitix` and [flake-parts](https://flake.parts)".into(),
            subtitle: String::new(),
            person: None,
            ctas: Vec::new(),
            ..Hero::default()
        };

        let html = render_hero(&hero, None);
        assert!(html.contains("<code>ignitix</code>"));
        assert!(html.contains("href=\"https://flake.parts\""));
        assert!(html.contains(">flake-parts</a>"));
        assert!(!html.contains("[flake-parts](https://flake.parts)"));
    }
}

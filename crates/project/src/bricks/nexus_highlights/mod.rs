use serde::Deserialize;

use crate::render::{escape_attr, escape_text, section_heading};

pub(crate) const MODULE: (&str, &str) = (
    "assets/plinth-nexus-highlights.mjs",
    include_str!("highlights.mjs"),
);

pub struct NexusHighlightsBrick;

impl super::ProjectBrick for NexusHighlightsBrick {
    fn name(&self) -> &'static str {
        "nexus_highlights"
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NexusHighlights {
    #[serde(default)]
    pub layout: NexusLayout,
    pub badge: Option<String>,
    #[serde(default = "default_id")]
    pub id: String,
    pub eyebrow: Option<String>,
    pub heading: Option<String>,
    pub intro: Option<String>,
    pub endpoint: String,
    pub ws_endpoint: Option<String>,
    pub snapshot_url: Option<String>,
    #[serde(default)]
    pub track: NexusTrack,
    #[serde(default = "default_max_items")]
    pub max_items: usize,
    pub fallback_href: Option<String>,
    pub fallback_label: Option<String>,
    pub pending_note: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum NexusLayout {
    #[default]
    Panel,
    Banner,
}

fn default_id() -> String {
    "nexus-highlights".into()
}

fn default_max_items() -> usize {
    6
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum NexusTrack {
    #[default]
    All,
    Sorrel,
    Phemus,
}

impl NexusTrack {
    fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Sorrel => "sorrel",
            Self::Phemus => "phemus",
        }
    }
}

impl NexusHighlights {
    pub(crate) fn validate(&self) -> impl Iterator<Item = &'static str> {
        use super::interactive::safe_url;
        [
            (
                !safe_url(&self.endpoint, &["http", "https"], false),
                "endpoint must be an HTTP(S) or root-relative URL",
            ),
            (
                self.ws_endpoint
                    .as_deref()
                    .is_some_and(|url| !safe_url(url, &["ws", "wss"], false)),
                "ws_endpoint must be a WS(S) or root-relative URL",
            ),
            (
                self.snapshot_url
                    .as_deref()
                    .is_some_and(|url| !safe_url(url, &["http", "https"], false)),
                "snapshot_url must be an HTTP(S) or root-relative URL",
            ),
            (
                self.fallback_href
                    .as_deref()
                    .is_some_and(|url| !safe_url(url, &["http", "https"], true)),
                "fallback_href must be a safe URL",
            ),
            (
                !(1..=50).contains(&self.max_items),
                "max_items must be between 1 and 50",
            ),
        ]
        .into_iter()
        .filter_map(|(invalid, message)| invalid.then_some(message))
    }
}

pub(crate) fn render(section: &NexusHighlights) -> String {
    let banner = section.layout == NexusLayout::Banner;
    let eyebrow = section.eyebrow.as_deref();
    let title = section.heading.as_deref().unwrap_or("");
    let intro = section.intro.as_deref().unwrap_or("");
    let note = section
        .pending_note
        .as_deref()
        .unwrap_or("Live public highlights appear here once published to Nexus.");
    let link = section
        .fallback_href
        .as_deref()
        .map_or_else(String::new, |href| {
            let href = escape_attr(href);
            let label = escape_text(section.fallback_label.as_deref().unwrap_or("Visit Nexus"));
            if banner {
                format!("<a class=\"pp-editorial-link\" href=\"{href}\">{label} <span aria-hidden=\"true\">→</span></a>")
            } else {
                format!("<p><a href=\"{href}\">{label}</a></p>")
            }
        });
    let (modifier, heading, link) = if banner {
        let badge = section.badge.as_deref().map_or_else(String::new, |badge| {
            format!(
                "<span class=\"pp-nexus-badge\">{}</span>",
                escape_text(badge)
            )
        });
        let heading = section_heading(eyebrow, title, "");
        let intro = if intro.is_empty() {
            String::new()
        } else {
            format!("<p class=\"pp-nexus-intro\">{}</p>", escape_text(intro))
        };
        (
            " pp-nexus-banner",
            format!("<div class=\"pp-nexus-banner-head\">{badge}{heading}</div>{intro}{link}"),
            String::new(),
        )
    } else {
        ("", section_heading(eyebrow, title, intro), link)
    };
    format!(
        "<section id=\"{}\" class=\"pp-section pp-nexus-section{modifier}\">{heading}\
         <div class=\"pp-nexus-highlights\" data-plinth-nexus-highlights data-endpoint=\"{}\" \
         data-ws-endpoint=\"{}\" data-snapshot-url=\"{}\" data-track=\"{}\" data-max-items=\"{}\" \
         tabindex=\"0\" role=\"region\" aria-label=\"Public highlights\">\
         <div class=\"pp-nexus-pending tartan-flow\"><p>{}</p>{link}</div>\
         <div class=\"pp-nexus-live\" aria-live=\"polite\" hidden></div></div></section>",
        escape_attr(&section.id),
        escape_attr(&section.endpoint),
        escape_attr(section.ws_endpoint.as_deref().unwrap_or("")),
        escape_attr(section.snapshot_url.as_deref().unwrap_or("")),
        section.track.as_str(),
        section.max_items,
        escape_text(note),
    )
}

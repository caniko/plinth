use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt::Write as _;

use super::{escape_attr, escape_text, page_url, site_origin};
use crate::{Page, ProjectSite, SiteFamily};

pub(crate) fn origin(site: &ProjectSite) -> Option<String> {
    let url = url::Url::parse(&site_origin(site)?).ok()?;
    Some(url.into())
}

// Keep routes case-sensitive and retain queries and fragments. URL parsing
// canonicalizes the authority and supplies the slash in https://host?query.
pub(crate) fn destination<'a>(origin: Option<&str>, href: &'a str) -> Cow<'a, str> {
    let trim = |s: &str| {
        if s.contains(['?', '#']) {
            s.len()
        } else {
            s.trim_end_matches('/').len()
        }
    };
    if href.starts_with('/') {
        return Cow::Borrowed(&href[..trim(href)]);
    }
    let Ok(url) = url::Url::parse(href) else {
        return Cow::Borrowed(href);
    };
    let mut canonical = String::from(url);
    if let Some(base) = origin.map(|s| s.trim_end_matches('/'))
        && let Some(tail) = canonical.strip_prefix(base)
        && (tail.is_empty() || tail.starts_with('/'))
    {
        canonical.drain(..base.len());
    }
    canonical.truncate(trim(&canonical));
    Cow::Owned(canonical)
}

pub(crate) fn navigation(
    site: &ProjectSite,
    page: &Page,
    family: &SiteFamily,
    toggle: &str,
) -> String {
    let mut html = String::new();
    let origin = origin(site);
    if !destination(origin.as_deref(), &family.href).is_empty() {
        let _ = write!(
            html,
            "<a class=\"pp-family-link\" href=\"{}\">",
            escape_attr(&family.href)
        );
        if let Some(src) = &family.mark_src {
            let _ = write!(
                html,
                "<img src=\"{}\" alt=\"\" width=\"20\" height=\"20\">",
                escape_attr(src)
            );
        }
        let _ = write!(html, "<span>by {}</span></a>", escape_text(&family.name));
    }

    let mut links = String::new();
    let mut actions = String::new();
    #[cfg(feature = "brick-company")]
    let company = site.company.is_some();
    #[cfg(not(feature = "brick-company"))]
    let company = false;
    for link in &site.nav {
        if super::empty_anchor(site, page, &link.href) {
            continue;
        }
        let label = escape_text(&link.label);
        let href = escape_attr(&link.href);
        if link.primary {
            let class = if company {
                "company-nav-primary"
            } else {
                "nav-primary"
            };
            let _ = write!(actions, "<a href=\"{href}\" class=\"{class}\">{label}</a>");
        } else {
            let _ = write!(links, "<a href=\"{href}\">{label}</a>");
        }
    }
    links.push_str(toggle);
    if !links.is_empty() {
        let (button, list) = if company {
            ("company-menu", "company-nav-links")
        } else {
            ("pp-menu", "nav-links")
        };
        let _ = write!(
            html,
            "<button type=\"button\" class=\"{button}\" aria-controls=\"company-navigation\" aria-expanded=\"false\" hidden>Menu</button><div class=\"{list}\" id=\"company-navigation\">{links}</div>"
        );
    }
    if !actions.is_empty() {
        let _ = write!(
            html,
            "<div class=\"pp-family-actions nav-links\">{actions}</div>"
        );
    }
    html
}

pub(super) fn directory<'a>(
    site: &ProjectSite,
    page: &Page,
    family: &'a SiteFamily,
    origin: Option<&str>,
) -> (String, HashSet<Cow<'a, str>>) {
    let mut destinations = HashSet::with_capacity(family.links.len());
    let current = page_url(site, &page.slug);
    let current = destination(origin, &current);
    let name = escape_text(&family.name);
    let mut html = format!(
        "<nav class=\"pp-family-nav\" aria-label=\"Explore {}\"><strong>Explore {name}</strong><ul>",
        escape_attr(&family.name)
    );
    for link in &family.links {
        if super::empty_anchor(site, page, &link.href) {
            continue;
        }
        let target = destination(origin, &link.href);
        let active = if target == current {
            " aria-current=\"page\""
        } else {
            ""
        };
        destinations.insert(target);
        let _ = write!(
            html,
            "<li><a href=\"{}\"{active}>{}</a></li>",
            escape_attr(&link.href),
            escape_text(&link.label)
        );
    }
    html.push_str("</ul></nav>");
    (html, destinations)
}

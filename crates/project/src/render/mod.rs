#![allow(clippy::format_collect)]

use std::fs;
use std::path::{Component, Path, PathBuf};

use thiserror::Error;

use crate::diagnostics::check_site;
use crate::{DiagnosticReport, Page, ProjectSection, ProjectSite, ProjectTheme};

pub(crate) mod family;
mod html;
#[cfg(test)]
mod tests;

/// Output file name for the copied nix-theme-broker stylesheet.
const BROKER_CSS_FILE: &str = "broker-theme.css";

pub(crate) const DEFAULT_BREAKPOINT: u16 = 760;
const MONO_REGULAR: &str = "fonts/plinth-ibm-plex-mono-regular.woff2";
const MONO_MEDIUM: &str = "fonts/plinth-ibm-plex-mono-medium.woff2";
pub(crate) const MONO_FONT_ASSETS: [(&str, &[u8]); 3] = [
    (
        MONO_REGULAR,
        include_bytes!("../company/IBMPlexMono-Regular.woff2"),
    ),
    (
        MONO_MEDIUM,
        include_bytes!("../company/IBMPlexMono-Medium.woff2"),
    ),
    (
        "fonts/IBMPlexMono-LICENSE.txt",
        include_bytes!("../company/IBMPlexMono-LICENSE.txt"),
    ),
];

#[cfg(feature = "brick-hero")]
pub use html::render_inline_text;
pub(crate) use html::*;

/// Options for controlling static site generation.
///
/// Specifies where to write output files and whether to inject a
/// development-reload script pointing at a given endpoint.
#[derive(Clone, Debug)]
pub struct RenderOptions {
    /// Directory into which all rendered HTML, CSS, and assets are written.
    pub output_dir: PathBuf,
    /// When `Some(url)`, a `<script>` tag for live reload is appended to
    /// every page.  The script polls `url` and reloads the page when the
    /// version changes.
    pub dev_reload_endpoint: Option<String>,
}

impl RenderOptions {
    #[must_use]
    pub fn new(output_dir: impl Into<PathBuf>) -> Self {
        Self {
            output_dir: output_dir.into(),
            dev_reload_endpoint: None,
        }
    }

    #[must_use]
    pub fn with_dev_reload(mut self, endpoint: impl Into<String>) -> Self {
        self.dev_reload_endpoint = Some(endpoint.into());
        self
    }
}

/// Errors that can occur during static site rendering.
#[derive(Debug, Error)]
pub enum RenderError {
    /// Output cleanup would remove an authoring input or the working directory.
    #[error("output directory {output} contains protected input {input}")]
    OutputOverlap {
        /// Resolved output directory.
        output: PathBuf,
        /// Input that would be removed.
        input: PathBuf,
    },
    /// The site configuration failed validation.
    #[error("site diagnostics failed: {0:?}")]
    Diagnostics(DiagnosticReport),
    /// A filesystem read or write operation failed.
    #[error("I/O error at {path}: {source}")]
    Io {
        /// The path that caused the I/O error.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
}

/// Renders the entire site to static HTML files.
///
/// Validates the site first, then writes every page as `{slug}/index.html`
/// (or `index.html` for the home page), copies all static assets, and
/// generates `style.css` from the site's theme.
pub fn render_static(site: &ProjectSite, options: &RenderOptions) -> Result<(), RenderError> {
    let checked = check_site(site);
    if checked.report.has_errors() {
        return Err(RenderError::Diagnostics(checked.report));
    }
    validate_output_directory(site, &options.output_dir)?;
    create_clean_dir(&options.output_dir)?;

    for asset in &site.assets {
        let target = options
            .output_dir
            .join(asset.target.trim_start_matches('/'));
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|source| RenderError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        fs::copy(&asset.source, &target).map_err(|source| RenderError::Io {
            path: target,
            source,
        })?;
    }

    if let Some(source) = &site.theme.broker_css {
        let target = options.output_dir.join(BROKER_CSS_FILE);
        fs::copy(source, &target).map_err(|error| RenderError::Io {
            path: source.clone(),
            source: error,
        })?;
    }

    write_file(&options.output_dir.join("style.css"), &stylesheet(site))?;
    if site.theme.mono_font_preset.is_some() {
        for (path, bytes) in MONO_FONT_ASSETS {
            write_bytes(&options.output_dir.join(path), bytes)?;
        }
    }
    #[cfg(all(feature = "brick-company", feature = "brick-hero"))]
    if site.company.as_ref().is_some_and(|company| {
        site.pages
            .iter()
            .any(|page| crate::company::render::has_orbital_hero(company, page))
    }) {
        write_file(
            &options.output_dir.join("orbital.mjs"),
            include_str!("../company/orbital.mjs"),
        )?;
    }
    #[cfg(feature = "brick-company")]
    if site.company.is_some() {
        write_file(
            &options.output_dir.join("company.js"),
            concat!(
                include_str!("menu.js"),
                "\n",
                include_str!("../company/motion.js")
            ),
        )?;
        if site.theme.font_url.as_deref() == Some(crate::company::FONT_URL) {
            let path = options
                .output_dir
                .join(crate::company::FONT_URL.trim_start_matches('/'));
            fs::create_dir_all(options.output_dir.join("fonts")).map_err(|source| {
                RenderError::Io {
                    path: path.clone(),
                    source,
                }
            })?;
            fs::write(&path, include_bytes!("../company/InterVariable.woff2"))
                .map_err(|source| RenderError::Io { path, source })?;
            write_file(
                &options.output_dir.join("fonts/Inter-LICENSE.txt"),
                include_str!("../company/Inter-LICENSE.txt"),
            )?;
        }
    }

    for (path, contents) in site.section_assets() {
        write_file(&options.output_dir.join(path), contents)?;
    }
    #[cfg(feature = "brick-widget")]
    for (&(page, section), bundle) in &checked.widgets {
        #[allow(irrefutable_let_patterns)]
        if let ProjectSection::Widget(widget) = &site.pages[page].sections[section] {
            let base = options
                .output_dir
                .join(widget.output_path())
                .join(&bundle.hash);
            for (path, bytes) in &bundle.files {
                write_bytes(&base.join(path), bytes)?;
            }
        }
    }
    #[cfg_attr(not(feature = "brick-widget"), allow(clippy::unused_enumerate_index))]
    for (_page_index, page) in site.pages.iter().enumerate() {
        let html = render_page(
            site,
            page,
            options,
            #[cfg(feature = "brick-widget")]
            |index| checked.widgets.get(&(_page_index, index)),
        );
        write_file(&options.output_dir.join(page.output_path()), &html)?;
    }

    #[cfg(feature = "brick-blog")]
    write_blog(site, options)?;

    write_machine_files(site, &options.output_dir)?;

    Ok(())
}

/// Reject cleanup destinations containing authoring inputs, resolving symlink aliases
/// and non-existing path suffixes before comparing paths. Generated subdirectories
/// beside the inputs remain valid destinations.
pub fn validate_output_directory(site: &ProjectSite, output: &Path) -> Result<(), RenderError> {
    let output = resolve_output_path(output)?;
    let cwd = std::env::current_dir().map_err(|source| RenderError::Io {
        path: PathBuf::from("."),
        source,
    })?;
    for input in std::iter::once(&cwd)
        .chain(site.source_paths.iter())
        .chain(site.assets.iter().map(|asset| &asset.source))
        .chain(site.theme.broker_css.iter())
    {
        let (target, links) = path_locations(input)?;
        for input in std::iter::once(target).chain(links) {
            if input.starts_with(&output) {
                return Err(RenderError::OutputOverlap { output, input });
            }
        }
    }
    #[cfg(feature = "brick-widget")]
    for section in site.pages.iter().flat_map(|page| &page.sections) {
        #[allow(irrefutable_let_patterns)]
        if let ProjectSection::Widget(widget) = section
            && !widget.bundle_dir.as_os_str().is_empty()
        {
            let (target, links) = path_locations(&widget.bundle_dir)?;
            if output.starts_with(&target)
                || target.starts_with(&output)
                || links.iter().any(|link| link.starts_with(&output))
            {
                return Err(RenderError::OutputOverlap {
                    output,
                    input: target,
                });
            }
        }
    }
    Ok(())
}

/// Resolve an output destination, including symlinks and non-existing suffixes.
/// Used by command preflights to detect collisions before any filesystem writes.
pub fn resolve_output_path(path: &Path) -> Result<PathBuf, RenderError> {
    Ok(path_locations(path)?.0)
}

fn path_locations(path: &Path) -> Result<(PathBuf, Vec<PathBuf>), RenderError> {
    let mut locations = Vec::new();
    let resolved = resolve_path(path, &mut locations, &mut 0)?;
    Ok((resolved, locations))
}

fn resolve_path(
    path: &Path,
    locations: &mut Vec<PathBuf>,
    link_count: &mut usize,
) -> Result<PathBuf, RenderError> {
    let absolute = std::path::absolute(path).map_err(|source| RenderError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            component => {
                resolved.push(component.as_os_str());
                // Cleanup removes the link entry even when its target is elsewhere.
                // Keep intermediate links too: they may be needed to reach an input.
                match fs::symlink_metadata(&resolved) {
                    Ok(meta) if meta.is_symlink() => {
                        *link_count += 1;
                        if *link_count > 40 {
                            return Err(RenderError::Io {
                                path: resolved,
                                source: std::io::Error::other("too many symbolic links"),
                            });
                        }
                        locations.push(resolved.clone());
                        let target =
                            fs::read_link(&resolved).map_err(|source| RenderError::Io {
                                path: resolved.clone(),
                                source,
                            })?;
                        // Walk the target rather than canonicalizing it opaquely:
                        // another link in that chain may itself be inside output.
                        resolved.pop();
                        resolved = resolve_path(&resolved.join(target), locations, link_count)?;
                    }
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(source) => {
                        return Err(RenderError::Io {
                            path: resolved,
                            source,
                        });
                    }
                }
            }
        }
    }
    Ok(resolved)
}

fn create_clean_dir(path: &Path) -> Result<(), RenderError> {
    if path.exists() {
        fs::remove_dir_all(path).map_err(|source| RenderError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    }
    fs::create_dir_all(path).map_err(|source| RenderError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn write_file(path: &Path, contents: &str) -> Result<(), RenderError> {
    write_bytes(path, contents.as_bytes())
}

fn write_bytes(path: &Path, contents: &[u8]) -> Result<(), RenderError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| RenderError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    fs::write(path, contents).map_err(|source| RenderError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Canonical domain with whitespace trimmed, or `None` when unset/blank.
fn canonical_domain(site: &ProjectSite) -> Option<&str> {
    site.canonical_domain
        .as_deref()
        .map(str::trim)
        .filter(|domain| !domain.is_empty())
}

/// Absolute origin for machine-readable files: the canonical domain when set,
/// otherwise an absolute `base_url`. Falls back to path-only URLs.
pub(crate) fn site_origin(site: &ProjectSite) -> Option<String> {
    if let Some(domain) = canonical_domain(site) {
        return Some(format!("https://{}", domain.trim_matches('/')));
    }
    let base = site.base_url.trim();
    if base.starts_with("http://") || base.starts_with("https://") {
        return Some(base.trim_end_matches('/').to_owned());
    }
    None
}

fn page_url(site: &ProjectSite, slug: &str) -> String {
    let path = if slug.is_empty() || slug == "index" {
        "/".to_owned()
    } else {
        format!("/{slug}/")
    };
    match site_origin(site) {
        Some(origin) => format!("{origin}{path}"),
        None => path,
    }
}

/// Machine-readable companions to the HTML pages: sitemap, robots, llms.txt,
/// a projects JSON index, and the Pages `CNAME` file when a canonical domain
/// is configured.
fn write_machine_files(site: &ProjectSite, out: &Path) -> Result<(), RenderError> {
    let mut sitemap = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for page in &site.pages {
        sitemap.push_str(&format!(
            "  <url><loc>{}</loc></url>\n",
            escape_attr(&page_url(site, &page.slug))
        ));
    }
    #[cfg(feature = "brick-blog")]
    if let Some(blog) = published_blog(site) {
        sitemap.push_str(&format!(
            "  <url><loc>{}</loc></url>\n",
            escape_attr(&page_url(site, "blog"))
        ));
        for post in &blog.posts {
            sitemap.push_str(&format!(
                "  <url><loc>{}</loc></url>\n",
                escape_attr(&page_url(site, &format!("blog/{}", post.slug)))
            ));
        }
    }
    sitemap.push_str("</urlset>\n");
    write_file(&out.join("sitemap.xml"), &sitemap)?;

    let mut robots = String::from("User-agent: *\nAllow: /\n");
    if let Some(origin) = site_origin(site) {
        robots.push_str(&format!("Sitemap: {origin}/sitemap.xml\n"));
    }
    write_file(&out.join("robots.txt"), &robots)?;

    let mut llms = format!("# {}\n\n> {}\n", site.title, one_line(&site.description));
    llms.push_str("\n## Pages\n");
    for page in &site.pages {
        let description = if page.description.is_empty() {
            &site.description
        } else {
            &page.description
        };
        llms.push_str(&format!(
            "\n- [{}]({}): {}",
            page.title,
            page_url(site, &page.slug),
            one_line(description)
        ));
    }
    #[cfg(feature = "brick-blog")]
    if let Some(blog) = published_blog(site) {
        llms.push_str(&format!("\n\n## {}", blog.title));
        for post in &blog.posts {
            let description = one_line(&post.description);
            llms.push_str(&format!(
                "\n- [{}]({})",
                post.title,
                page_url(site, &format!("blog/{}", post.slug))
            ));
            if !description.is_empty() {
                llms.push_str(&format!(": {description}"));
            }
        }
    }
    if !site.projects.is_empty() {
        llms.push_str("\n\n## Projects");
        for project in &site.projects {
            let mut line = format!("\n- [{}]({})", project.title, project.url);
            if let Some(description) = project
                .description
                .as_deref()
                .map(one_line)
                .filter(|description| !description.is_empty())
            {
                line.push_str(&format!(": {description}"));
            }
            let mut extra = Vec::new();
            if let Some(source) = project
                .source_url
                .as_deref()
                .filter(|source| !source.is_empty())
            {
                extra.push(format!("Source: {source}"));
            }
            if let Some(demo) = project.demo_url.as_deref().filter(|demo| !demo.is_empty()) {
                extra.push(format!("Demo: {demo}"));
            }
            for link in &project.links {
                extra.push(format!("{}: {}", link.label, link.href));
            }
            if !extra.is_empty() {
                line.push_str(&format!(" ({})", extra.join("; ")));
            }
            llms.push_str(&line);
        }
    }
    llms.push('\n');
    write_file(&out.join("llms.txt"), &llms)?;

    let projects =
        serde_json::to_string_pretty(&site.projects).map_err(|source| RenderError::Io {
            path: out.join("projects.json"),
            source: std::io::Error::other(source),
        })?;
    write_file(&out.join("projects.json"), &(projects + "\n"))?;

    if let Some(domain) = canonical_domain(site) {
        write_file(&out.join("CNAME"), &format!("{domain}\n"))?;
    }

    Ok(())
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn render_page<#[cfg(feature = "brick-widget")] 'a>(
    site: &ProjectSite,
    page: &Page,
    options: &RenderOptions,
    #[cfg(feature = "brick-widget")] bundle: impl Fn(usize) -> Option<&'a crate::bricks::widget::Bundle>,
) -> String {
    let mut main = String::new();
    #[cfg(feature = "brick-company")]
    if site.company.is_some()
        && !page.sections.iter().any(|section| match section {
            #[cfg(feature = "brick-hero")]
            ProjectSection::Hero(_) => true,
            _ => false,
        })
    {
        main.push_str(&format!(
            "<h1 class=\"company-page-title\">{}</h1>",
            escape_text(&page.title)
        ));
    }
    #[cfg_attr(not(feature = "brick-widget"), allow(clippy::unused_enumerate_index))]
    for (_index, section) in page.sections.iter().enumerate() {
        main.push_str(&render_section(
            site,
            page,
            section,
            #[cfg(feature = "brick-widget")]
            bundle(_index),
        ));
    }
    render_document(site, page, &main, options)
}

/// Wraps `main` in the site's document shell: head metadata, theme, nav,
/// footer and scripts. Section pages and generated pages (the blog) share it.
fn render_document(site: &ProjectSite, page: &Page, main: &str, options: &RenderOptions) -> String {
    // Keep the generator marker framework-neutral: project sites are static
    // output and no longer depend on the retired Leptos renderer.
    let generator_marker = "<meta name=\"generator\" content=\"plinth-project\">";
    let json_ld = primary_person(site).map_or_else(String::new, |person| {
        format!(
            "<script type=\"application/ld+json\">{{\"@context\":\"https://schema.org\",\"@type\":\"WebSite\",\"name\":\"{}\",\"author\":{{\"@type\":\"Person\",\"name\":\"{}\",\"url\":\"{}\"}}}}</script>",
            escape_json(&site.title),
            escape_json(&person.name),
            escape_json(&person.url),
        )
    });

    let stylesheets = site
        .stylesheets
        .iter()
        .map(|href| format!("<link rel=\"stylesheet\" href=\"{}\">", escape_attr(href)))
        .collect::<String>();
    let modules = page
        .sections
        .iter()
        .filter_map(ProjectSection::module_asset)
        .map(|(path, _)| path)
        .collect::<std::collections::BTreeSet<_>>();
    let scripts = modules
        .into_iter()
        .map(|path| format!("<script type=\"module\" src=\"/{path}\"></script>"))
        .collect::<String>();

    #[cfg(feature = "brick-company")]
    if let Some(company) = &site.company {
        let breakpoint = company.header.breakpoint();
        let mut body = crate::company::render::navigation(site, page);
        body.push_str("<main id=\"main-content\">");
        body.push_str(main);
        body.push_str("</main>");
        body.push_str(&render_footer(site, page));
        body.push_str(&scripts);
        if body.contains("data-copy=") || body.contains("data-lightbox-image=") {
            body.push_str(interaction_script());
        }
        if let Some(endpoint) = &options.dev_reload_endpoint {
            body.push_str(&dev_reload_script(endpoint));
        }
        return format!(
            "<!DOCTYPE html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} - {}</title><meta name=\"description\" content=\"{}\">{}<link rel=\"stylesheet\" href=\"/style.css\">{stylesheets}</head><body class=\"company-site\" data-nav-breakpoint=\"{breakpoint}\" data-motion-enabled=\"{}\" data-motion-state=\"static\" style=\"--pc-motion-duration:{}s;--pc-motion-intensity:{}\">{body}</body></html>",
            escape_attr(&company.language),
            escape_text(&page.title),
            escape_text(&site.title),
            escape_attr(if page.description.is_empty() {
                &site.description
            } else {
                &page.description
            }),
            crate::company::render::metadata(site, page, &page_url(site, &page.slug)),
            company.motion.is_enabled(),
            company.motion.duration_secs,
            company.motion.intensity
        );
    }

    let broker = site.theme.broker_css.is_some();
    let mut body = String::new();
    body.push_str(&render_nav(site, page));
    body.push_str("<main>");
    body.push_str(main);
    body.push_str("</main>");
    body.push_str(&render_footer(site, page));
    body.push_str(&scripts);
    if site.family.is_some() {
        body.push_str(concat!("<script>", include_str!("menu.js"), "</script>"));
    }
    body.push_str(interaction_script());
    if body.contains("data-platforms=") {
        body.push_str(PLATFORM_SCRIPT);
    }
    if broker {
        body.push_str(THEME_TOGGLE_SCRIPT);
    }
    if let Some(endpoint) = &options.dev_reload_endpoint {
        body.push_str(&dev_reload_script(endpoint));
    }

    let canonical = canonical_domain(site).map_or_else(String::new, |_| {
        format!(
            "<link rel=\"canonical\" href=\"{}\">",
            escape_attr(&page_url(site, &page.slug))
        )
    });

    let description = if page.description.is_empty() {
        &site.description
    } else {
        &page.description
    };
    let favicon = site.favicon.as_deref().map_or_else(String::new, |href| {
        let svg = if href.ends_with(".svg") {
            " type=\"image/svg+xml\""
        } else {
            ""
        };
        format!("<link rel=\"icon\" href=\"{}\"{svg}>", escape_attr(href))
    });
    let social = site.og_image.as_deref().map_or_else(String::new, |image| {
        let domain = canonical_domain(site);
        let image = match domain {
            Some(domain) if image.starts_with('/') && !image.starts_with("//") => {
                format!("https://{}{image}", domain.trim_matches('/'))
            }
            _ => image.to_owned(),
        };
        let url = domain.map_or_else(String::new, |_| {
            format!(
                "<meta property=\"og:url\" content=\"{}\">",
                escape_attr(&page_url(site, &page.slug))
            )
        });
        format!(
            "<meta property=\"og:title\" content=\"{}\"><meta property=\"og:description\" content=\"{}\"><meta property=\"og:type\" content=\"website\">{url}<meta property=\"og:image\" content=\"{}\"><meta name=\"twitter:card\" content=\"summary_large_image\">",
            escape_attr(&page.title),
            escape_attr(description),
            escape_attr(&image),
        )
    });
    format!(
        "<!DOCTYPE html><html lang=\"en\"{}><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} - {}</title><meta name=\"description\" content=\"{}\">{}{}{}{favicon}{social}{}<link rel=\"stylesheet\" href=\"/style.css\">{stylesheets}</head><body{}>{}</body></html>",
        if page.scalable_text {
            " class=\"scalable-text\""
        } else {
            ""
        },
        escape_text(&page.title),
        escape_text(&site.title),
        escape_attr(description),
        generator_marker,
        json_ld,
        canonical,
        if broker { BROKER_HEAD } else { "" },
        if broker { " class=\"pp-minimal\"" } else { "" },
        body
    )
}

fn render_nav(site: &ProjectSite, page: &Page) -> String {
    let toggle = if site.theme.broker_css.is_some() {
        THEME_TOGGLE_BUTTON
    } else {
        ""
    };
    let href = escape_attr(if site.base_url.is_empty() {
        "/"
    } else {
        &site.base_url
    });
    let title = escape_text(&site.title);
    if let Some(family) = &site.family {
        let links = family::navigation(site, page, family, toggle);
        return format!(
            "<nav class=\"top-nav\" aria-label=\"Main navigation\" data-nav-breakpoint=\"{DEFAULT_BREAKPOINT}\"><div class=\"nav-inner pp-family-bar\"><a href=\"{href}\" class=\"nav-brand\">{title}</a>{links}</div></nav>"
        );
    }
    let links = site
        .nav
        .iter()
        .map(|link| {
            format!(
                "<a href=\"{}\"{}>{}</a>",
                escape_attr(&link.href),
                if link.primary {
                    " class=\"nav-primary\""
                } else {
                    ""
                },
                escape_text(&link.label)
            )
        })
        .collect::<String>();
    format!(
        "<nav class=\"top-nav\"><div class=\"nav-inner\"><a href=\"{href}\" class=\"nav-brand\">{title}</a><div class=\"nav-links\">{links}{toggle}</div></div></nav>"
    )
}

fn empty_anchor(_site: &ProjectSite, _page: &Page, _href: &str) -> bool {
    #[cfg(feature = "brick-company")]
    if _site.company.is_some() {
        return crate::company::render::empty_anchor(_site, _page, _href);
    }
    false
}

fn render_footer(site: &ProjectSite, page: &Page) -> String {
    let origin = site.family.as_ref().and_then(|_| family::origin(site));
    let (directory, destinations) = site
        .family
        .as_ref()
        .map_or_else(Default::default, |family| {
            family::directory(site, page, family, origin.as_deref())
        });
    let links = site
        .footer_links
        .iter()
        .filter(|link| {
            !empty_anchor(site, page, &link.href)
                && (destinations.is_empty()
                    || !destinations.contains(&family::destination(origin.as_deref(), &link.href)))
        })
        .map(|link| {
            format!(
                "<a href=\"{}\">{}</a>",
                escape_attr(&link.href),
                escape_text(&link.label)
            )
        })
        .collect::<String>();
    let attribution = primary_person(site).map_or_else(String::new, |person| {
        format!(
            "<p class=\"person-attribution\">Maintained by <a href=\"{}\"{}>{}</a></p>",
            escape_attr(&person.url),
            external_attrs(&person.url),
            escape_text(&person.name)
        )
    });
    format!(
        "<footer class=\"site-footer\">{directory}<div class=\"footer-inner\"><div><p>{}</p>{}</div><div class=\"footer-links\">{}</div></div></footer>",
        escape_text(&site.footer_note),
        attribution,
        links
    )
}

fn render_section(
    _site: &ProjectSite,
    _page: &Page,
    section: &ProjectSection,
    #[cfg(feature = "brick-widget")] bundle: Option<&crate::bricks::widget::Bundle>,
) -> String {
    #[allow(unreachable_patterns)]
    match section {
        #[cfg(feature = "brick-widget")]
        ProjectSection::Widget(widget) => {
            crate::bricks::widget::render(widget, bundle.expect("widget bundle was validated"))
        }
        #[cfg(feature = "brick-nexus-highlights")]
        ProjectSection::NexusHighlights(highlights) => {
            crate::bricks::nexus_highlights::render(highlights)
        }
        #[cfg(feature = "brick-company")]
        ProjectSection::Company(section) => crate::company::render::section(_site, section),
        #[cfg(feature = "brick-hero")]
        ProjectSection::Hero(hero) => {
            #[cfg(feature = "brick-company")]
            if _site.company.is_some() {
                return crate::company::render::hero(_site, _page, hero);
            }
            crate::bricks::hero::render::render_hero(
                hero,
                hero.person
                    .as_deref()
                    .and_then(|id| person_by_id(_site, id)),
            )
        }
        #[cfg(feature = "brick-feature-grid")]
        ProjectSection::FeatureGrid(grid) => {
            crate::bricks::feature_grid::render::render_feature_grid(grid)
        }
        #[cfg(feature = "brick-install")]
        ProjectSection::Install(install) => crate::bricks::install::render::render_install(install),
        #[cfg(feature = "brick-screenshot-grid")]
        ProjectSection::ScreenshotGrid(grid) => {
            crate::bricks::screenshot_grid::render::render_screenshots(grid)
        }
        #[cfg(feature = "brick-capability-matrix")]
        ProjectSection::CapabilityMatrix(matrix) => {
            crate::bricks::capability_matrix::render::render_capability_matrix(matrix)
        }
        #[cfg(feature = "brick-comparison")]
        ProjectSection::Comparison(comparison) => {
            crate::bricks::comparison::render::render_comparison(comparison)
        }
        #[cfg(feature = "brick-person-mention")]
        ProjectSection::PersonMention(mention) => {
            crate::bricks::person_mention::render::render_person_mention(mention)
        }
        #[cfg(feature = "brick-project-grid")]
        ProjectSection::ProjectGrid(grid) => {
            crate::bricks::project_grid::render::render_project_grid(grid, &_site.projects)
        }
        #[cfg(feature = "brick-workflow-steps")]
        ProjectSection::WorkflowSteps(workflow) => {
            crate::bricks::workflow_steps::render::render_workflow_steps(workflow)
        }
        #[cfg(feature = "brick-audience-grid")]
        ProjectSection::AudienceGrid(grid) => {
            crate::bricks::audience_grid::render::render_audience_grid(grid)
        }
        #[cfg(feature = "brick-trust-panel")]
        ProjectSection::TrustPanel(panel) => {
            crate::bricks::trust_panel::render::render_trust_panel(panel)
        }
        #[cfg(feature = "brick-content")]
        ProjectSection::Content(content) => crate::bricks::content::render::render_content(content),
        #[cfg(feature = "brick-custom")]
        ProjectSection::Custom(custom) => (custom.render)(),
        _ => String::new(),
    }
}

fn primary_person(site: &ProjectSite) -> Option<&plinth_person::PersonReference> {
    site.primary_person
        .as_deref()
        .and_then(|id| person_by_id(site, id))
}

fn person_by_id<'a>(site: &'a ProjectSite, id: &str) -> Option<&'a plinth_person::PersonReference> {
    site.people.iter().find(|person| person.id == id)
}

fn interaction_script() -> &'static str {
    r#"<script>
document.addEventListener('click', async event => {
  const button = event.target.closest('[data-copy]');
  if (!button) return;
  try {
    await navigator.clipboard.writeText(button.dataset.copy);
    button.textContent = 'Copied';
    setTimeout(() => { button.textContent = 'Copy'; }, 1200);
  } catch (_) {
    button.textContent = 'Select';
  }
});

(() => {
  let lastTrigger = null;
  const dialog = document.createElement('dialog');
  const supportsModal = typeof dialog.showModal === 'function';
  dialog.className = 'image-lightbox';
  dialog.setAttribute('aria-label', 'Enlarged image');
  dialog.innerHTML = '<div class=\"image-lightbox-panel\"><button type=\"button\" class=\"image-lightbox-close\" aria-label=\"Close enlarged image\" autofocus>Close</button><img alt=\"\"><p></p></div>';
  if (supportsModal) document.body.appendChild(dialog);

  const image = dialog.querySelector('img');
  const caption = dialog.querySelector('p');
  const closeButton = dialog.querySelector('button');

  dialog.addEventListener('close', () => {
    if (dialog.open) return;
    dialog.classList.remove('open');
    image.removeAttribute('src');
    document.body.classList.remove('lightbox-open');
    if (lastTrigger) lastTrigger.focus();
    lastTrigger = null;
  });

  document.addEventListener('click', event => {
    if (event.defaultPrevented) return;
    const trigger = event.target.closest('[data-lightbox-image]');
    if (!trigger) return;
    const anchor = trigger.closest('a[href]');
    // Modified or non-primary clicks on an anchor belong to the browser (new tab, new window).
    if (anchor && (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey || event.button !== 0)) return;
    const still = trigger.dataset.lightboxStill;
    const prefersReduced = Boolean(still && window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
    const src = prefersReduced ? still : trigger.dataset.lightboxImage;
    if (!supportsModal) {
      if (anchor && !prefersReduced) return;
      try {
        const url = new URL(src, document.baseURI);
        if (url.protocol === 'http:' || url.protocol === 'https:') {
          if (anchor) event.preventDefault();
          window.location.href = url.href;
        }
      } catch (_) {} // Ignore malformed image URLs.
      return;
    }
    // Open the modal instead of following the link.
    event.preventDefault();
    lastTrigger = trigger;
    image.src = src;
    image.alt = trigger.dataset.lightboxAlt || '';
    caption.textContent = trigger.dataset.lightboxCaption || trigger.dataset.lightboxAlt || '';
    dialog.showModal();
    dialog.classList.add('open');
    document.body.classList.add('lightbox-open');
  });

  closeButton.addEventListener('click', () => dialog.close());
  dialog.addEventListener('click', event => {
    if (event.target === dialog) dialog.close();
  });
})();
</script>"#
}

const PLATFORM_SCRIPT: &str = r#"<script>
(() => {
  // Install routes tagged with data-platforms: show the visitor's OS first, keep the rest one click away.
  if (/android|iphone|ipad|ipod/i.test(navigator.userAgent)) return;
  const ua = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || '';
  const os = /^win/i.test(ua) ? 'windows' : /^mac/i.test(ua) ? 'macos' : /linux/i.test(ua) ? 'linux' : '';
  // iPadOS Safari in desktop mode reports a Mac platform.
  if (!os || (os === 'macos' && navigator.maxTouchPoints > 1)) return;
  document.querySelectorAll('.install-section').forEach(section => {
    const heading = section.querySelector('.section-heading');
    if (!heading) return;
    const tagged = [...section.querySelectorAll('article[data-platforms]')];
    const matches = tagged.filter(route => route.dataset.platforms.split(' ').includes(os));
    if (!matches.length) return;
    const others = tagged.filter(route => !matches.includes(route));
    const controls = [];
    section.querySelectorAll('.install-routes, .secondary-routes').forEach((grid, index) => {
      grid.prepend(...matches.filter(route => route.parentNode === grid));
      if (!others.some(route => route.parentNode === grid)) return;
      if (!grid.id) {
        const base = (section.id || '').trim().replace(/\s+/g, '-') || 'install';
        let id = `${base}-platform-routes-${index}`;
        while (document.getElementById(id)) id += '-';
        grid.id = id;
      }
      if (!/\s/.test(grid.id)) controls.push(grid.id);
    });
    if (!others.length) return;
    const toggle = document.createElement('button');
    toggle.type = 'button';
    toggle.className = 'btn btn-secondary show-all-platforms';
    if (controls.length) toggle.setAttribute('aria-controls', controls.join(' '));
    let expanded = false;
    function update() {
      others.forEach(route => { route.hidden = !expanded; });
      toggle.setAttribute('aria-expanded', String(expanded));
      toggle.textContent = expanded ? 'Show fewer platforms' : 'Show all platforms';
    }
    update();
    toggle.addEventListener('click', () => {
      expanded = !expanded;
      update();
    });
    heading.appendChild(toggle);
  });
})();
</script>"#;

fn dev_reload_script(endpoint: &str) -> String {
    format!(
        r#"<script>
(() => {{
  const endpoint = "{}";
  let version = null;
  async function poll() {{
    try {{
      const response = await fetch(endpoint, {{ cache: 'no-store' }});
      if (!response.ok) return;
      const next = await response.text();
      if (version === null) {{
        version = next;
      }} else if (version !== next) {{
        window.location.reload();
      }}
    }} catch (_) {{}}
  }}
  setInterval(poll, 700);
  poll();
}})();
</script>"#,
        escape_attr(endpoint)
    )
}

/// Escapes a string for safe embedding inside a JSON string literal.
///
/// Replaces backslash, double-quote, and newline characters.
fn escape_json(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

/// Builds the complete stylesheet string for the site.
///
/// Prepends CSS custom-property theme variables from the site's theme
/// configuration to the content of `style.css`.
fn stylesheet(site: &ProjectSite) -> String {
    let mut css = format!(
        "@layer base, tartan-layout, layout, components, prose, minimal, editorial;\n{}\n{}\n{}",
        theme_styles(&site.theme),
        tartan_ui_assets::LAYOUT_STYLES,
        include_str!("../style.css")
    );
    #[cfg(feature = "brick-company")]
    let breakpoint = if let Some(company) = &site.company {
        use std::fmt::Write as _;
        let bp = company.header.breakpoint();
        css.push_str(&include_str!("../company/style.css").replace(
            "(max-width: 759px), (width < 760px)",
            &format!("(max-width: {}px), (width < {bp}px)", bp - 1),
        ));
        if let Some(height) = &company.header.height {
            let _ = write!(
                css,
                "@layer editorial{{.company-site{{--pc-header-height:{}}}}}",
                height.trim()
            );
        }
        bp
    } else {
        DEFAULT_BREAKPOINT
    };
    #[cfg(not(feature = "brick-company"))]
    let breakpoint = DEFAULT_BREAKPOINT;
    css.push_str(&include_str!("../editorial.css").replace(
        "(min-width: 760px)",
        &format!("(min-width: {breakpoint}px)"),
    ));
    css.push_str(blog_styles(site));
    if site.family.is_some() {
        css.push_str(
            &include_str!("family.css")
                .replace("(width < 760px)", &format!("(width < {breakpoint}px)")),
        );
    }
    #[cfg(feature = "brick-hero")]
    if site
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .any(|section| matches!(section, ProjectSection::Hero(hero) if !hero.frames.is_empty()))
    {
        css.push_str(include_str!("../bricks/hero/frames.css"));
    }
    #[cfg(feature = "brick-company")]
    let project = site.company.is_none();
    #[cfg(not(feature = "brick-company"))]
    let project = true;
    if project && site.pages.iter().any(|page| page.scalable_text) {
        css.push_str(include_str!("../scalable-text.css"));
    }
    css
}

/// Blog stylesheet fragment, or the empty string when the site has no
/// published posts. Sites without `[blog]` keep their byte-identical output.
fn blog_styles(_site: &ProjectSite) -> &'static str {
    #[cfg(feature = "brick-blog")]
    if published_blog(_site).is_some() {
        return include_str!("../bricks/blog/style.css");
    }
    ""
}

/// CSS custom properties for the theme, plus an optional `@font-face` request.
///
/// Returns `:root{--pp-*:...}` from the configured colours, or `--tb-*` role
/// aliases when a broker stylesheet is set.
pub fn theme_styles(theme: &ProjectTheme) -> String {
    let mut css = String::from(":root{");
    if let Some(family) = &theme.font_family {
        css.push_str(&format!(
            "--pp-font-family:\"{}\";",
            escape_css_string(family)
        ));
    }
    let mono = match theme.mono_font_preset {
        Some(crate::MonoFontPreset::IbmPlexMono) => Some("IBM Plex Mono"),
        None => theme.mono_font_family.as_deref(),
    };
    if let Some(family) = mono {
        css.push_str(&format!(
            "--pp-font-mono:\"{}\",ui-monospace,monospace;",
            escape_css_string(family)
        ));
    }
    for (name, value, valid) in [
        (
            "--pp-surface-hover",
            &theme.surface_hover,
            crate::diagnostics::css_color as fn(&str) -> bool,
        ),
        ("--pp-radius", &theme.radius, crate::diagnostics::css_length),
        (
            "--pp-max-width",
            &theme.max_width,
            crate::diagnostics::css_length,
        ),
    ] {
        if value.as_deref().is_some_and(valid) {
            push_var(&mut css, name, value);
        }
    }
    if let Some(surface) = &theme.hero_surface {
        for (name, value) in surface.colors() {
            if value.as_deref().is_some_and(crate::diagnostics::css_color) {
                push_var(&mut css, &format!("--pp-hero-{name}"), value);
            }
        }
        if surface
            .grid_size
            .as_deref()
            .is_some_and(crate::diagnostics::css_length)
        {
            push_var(&mut css, "--pp-hero-grid-size", &surface.grid_size);
        }
    }
    if let Some(surface) = &theme.chrome_surface {
        for (name, value) in surface.colors() {
            if value.as_deref().is_some_and(crate::diagnostics::css_color) {
                push_var(&mut css, &format!("--pp-chrome-{name}"), value);
            }
        }
    }
    let broker = theme.broker_css.is_some();
    // The broker owns the muted accent role; the configured soft colour (or the
    // derived tint) is only the fallback for an older broker stylesheet.
    let accent_soft = theme
        .accent_soft
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map_or_else(
            || "color-mix(in srgb,var(--pp-accent) 16%,transparent)".to_owned(),
            str::to_owned,
        );
    // With a broker stylesheet each `--pp-*` aliases a `--tb-*` role and the
    // configured colour (or preset) is the fallback, so a missing broker file
    // degrades to the pre-broker look.
    for (name, value, role) in [
        ("--pp-paper", &theme.paper, "--tb-ui-background"),
        ("--pp-surface", &theme.surface, "--tb-ui-surface"),
        ("--pp-ink", &theme.ink, "--tb-ui-foreground"),
        ("--pp-ink-soft", &theme.ink_soft, "--tb-ui-foreground-muted"),
        ("--pp-line", &theme.line, "--tb-ui-border"),
        ("--pp-accent", &theme.accent, "--tb-ui-accent"),
        (
            "--pp-accent-soft",
            &theme.accent_soft,
            "--tb-ui-accent-muted",
        ),
        ("--pp-secondary", &theme.secondary, "--tb-status-success"),
        ("--pp-warning", &theme.warning, "--tb-status-warning"),
        ("--pp-rust", &theme.rust, "--tb-status-error"),
    ] {
        if !broker {
            push_var(&mut css, name, value);
        } else if name == "--pp-accent-soft" {
            // The broker owns the muted accent role; the configured soft colour
            // (or the derived tint) is only the fallback.
            push_alias(&mut css, name, role, &Some(accent_soft.clone()));
        } else {
            push_alias(&mut css, name, role, value);
        }
    }
    if broker {
        // UI state roles are optional: newer broker variants add them, and an
        // older stylesheet falls back to the pre-existing semantic colours.
        for (name, role, fallback) in [
            (
                "--pp-accent-hover",
                "--tb-ui-accent-hover",
                // Optional like ink-bright: link and button use sites keep their own
                // pre-broker hover fallbacks.
                "",
            ),
            (
                "--pp-accent-active",
                "--tb-ui-accent-active",
                "var(--pp-accent-hover)",
            ),
            ("--pp-on-accent", "--tb-ui-on-accent", "var(--pp-paper)"),
            ("--pp-focus", "--tb-ui-focus", "var(--pp-accent)"),
            // Optional: each use site keeps its own fallback (accent in base,
            // inherited ink in minimal).
            ("--pp-link", "--tb-ui-link", ""),
            (
                "--pp-selection-background",
                "--tb-ui-selection-background",
                "var(--pp-accent)",
            ),
            (
                "--pp-selection-foreground",
                "--tb-ui-selection-foreground",
                "var(--pp-paper)",
            ),
            ("--pp-panel", "--tb-ui-background-alt", "var(--pp-paper)"),
            (
                "--pp-surface-alt",
                "--tb-ui-surface-alt",
                "var(--pp-surface)",
            ),
            (
                "--pp-ink-subtle",
                "--tb-ui-foreground-subtle",
                "var(--pp-ink-soft)",
            ),
            (
                "--pp-ink-bright",
                "--tb-ui-foreground-bright",
                // Each CSS use site retains its own pre-broker fallback.
                "",
            ),
            (
                "--pp-line-subtle",
                "--tb-ui-border-subtle",
                "var(--pp-line)",
            ),
        ] {
            push_alias_expr(&mut css, name, role, fallback);
        }
    }
    css.push('}');
    if let (Some(family), Some(url)) = (&theme.font_family, &theme.font_url) {
        css.push_str(&format!(
            "@font-face{{font-family:\"{}\";src:url(\"{}\") format(\"woff2\");font-weight:100 900;font-style:normal;font-display:swap;}}",
            escape_css_string(family), escape_css_string(url),
        ));
    }
    match (theme.mono_font_preset, mono, theme.mono_font_url.as_deref()) {
        (Some(crate::MonoFontPreset::IbmPlexMono), Some(family), _) => {
            for (weight, path) in [(400, MONO_REGULAR), (500, MONO_MEDIUM)] {
                css.push_str(&format!("@font-face{{font-family:\"{family}\";src:url(\"/{path}\") format(\"woff2\");font-weight:{weight};font-style:normal;font-display:swap;}}"));
            }
        }
        (None, Some(family), Some(url)) => css.push_str(&format!(
            "@font-face{{font-family:\"{}\";src:url(\"{}\") format(\"woff2\");font-style:normal;font-display:swap;}}",
            escape_css_string(family), escape_css_string(url),
        )),
        _ => {}
    }
    for (scope, selector, base_colors, has_bg) in [
        (
            "hero",
            ":is(.hero, .company-hero)",
            theme
                .hero_surface
                .as_ref()
                .map(|s| s.colors()[..8].to_vec()),
            theme
                .hero_surface
                .as_ref()
                .and_then(|s| s.background.as_deref())
                .is_some_and(crate::diagnostics::css_color),
        ),
        (
            "chrome",
            ":is(.company-header, .top-nav, .site-footer)",
            theme.chrome_surface.as_ref().map(|s| s.colors().to_vec()),
            theme
                .chrome_surface
                .as_ref()
                .and_then(|s| s.background.as_deref())
                .is_some_and(crate::diagnostics::css_color),
        ),
    ] {
        if let Some(colors) = base_colors {
            use std::fmt::Write as _;
            let _ = write!(css, "@layer editorial{{{selector}{{");
            for (name, value) in colors {
                if value.as_deref().is_some_and(crate::diagnostics::css_color) {
                    let role = if name == "background" { "paper" } else { name };
                    let _ = write!(css, "--pp-{role}:var(--pp-{scope}-{name});");
                }
            }
            css.push_str("--tartan-line:var(--pp-line,#30363d);--tartan-surface:var(--pp-surface,#161b22);--tartan-ink:var(--pp-ink,#e6edf3);--tartan-accent:var(--pp-accent,#58a6ff);color:var(--tartan-ink);");
            if has_bg {
                css.push_str("background-color:var(--pp-paper);");
            }
            css.push_str("}}");
        }
    }
    css
}

fn escape_css_string(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !ch.is_control())
        .flat_map(|ch| {
            if matches!(ch, '\\' | '"') {
                vec!['\\', ch]
            } else {
                vec![ch]
            }
        })
        .collect()
}

fn push_var(css: &mut String, name: &str, value: &Option<String>) {
    if let Some(value) = value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        css.push_str(name);
        css.push(':');
        css.push_str(&escape_css_value(value));
        css.push(';');
    }
}

fn push_alias(css: &mut String, name: &str, role: &str, fallback: &Option<String>) {
    let fallback = fallback
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_default();
    push_alias_expr(css, name, role, fallback);
}

fn push_alias_expr(css: &mut String, name: &str, role: &str, fallback: &str) {
    css.push_str(name);
    css.push_str(":var(");
    css.push_str(role);
    if !fallback.is_empty() {
        css.push(',');
        css.push_str(&escape_css_value(fallback));
    }
    css.push_str(");");
}

fn escape_css_value(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !matches!(ch, '{' | '}' | ';' | '<' | '>' | '\\'))
        .collect()
}

/// Head fragment for broker sites: the broker stylesheet (before `style.css`)
/// and a script that applies a stored light/dark mode and palette before first
/// paint, so a choice made in a tartan-ui app on the same origin carries over.
/// `system` stores nothing, leaving the `prefers-color-scheme` media query in
/// charge; stored palettes are untrusted, so only `[a-z0-9-]` ids apply.
// ponytail: copy of tartan-ui's `THEME_INIT_SCRIPT` (tartan-ui-assets, e5a2811);
// use the constant once plinth takes a tartan-ui revision that new, whose
// layout.css also changes the non-broker output.
const BROKER_HEAD: &str = concat!(
    "<link rel=\"stylesheet\" href=\"/broker-theme.css\">",
    "<script>try{var d=document.documentElement,s=localStorage,",
    "t=s.getItem('tartan-theme'),p=s.getItem('tartan-palette');",
    "if(t==='light'||t==='dark')d.setAttribute('data-theme',t);",
    "if(p&&/^[a-z0-9-]{1,32}$/.test(p))d.setAttribute('data-palette',p)}catch(e){}</script>"
);

/// Segmented system / light / dark control with Lucide icons (ISC licence,
/// 16px, 1.5 stroke, `currentColor`). Hidden until the script below enables
/// it, so there is no inert control without JS.
const THEME_TOGGLE_BUTTON: &str = concat!(
    "<div class=\"theme-toggle\" role=\"group\" aria-label=\"Theme\" data-theme-toggle hidden>",
    "<button type=\"button\" data-theme-mode=\"system\" aria-label=\"System theme\" title=\"System\" aria-pressed=\"false\">",
    "<svg viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><rect width=\"20\" height=\"14\" x=\"2\" y=\"3\" rx=\"2\"/><path d=\"M8 21h8M12 17v4\"/></svg></button>",
    "<button type=\"button\" data-theme-mode=\"light\" aria-label=\"Light theme\" title=\"Light\" aria-pressed=\"false\">",
    "<svg viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"12\" cy=\"12\" r=\"4\"/><path d=\"M12 2v2M12 20v2m-7.07-17.07 1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41\"/></svg></button>",
    "<button type=\"button\" data-theme-mode=\"dark\" aria-label=\"Dark theme\" title=\"Dark\" aria-pressed=\"false\">",
    "<svg viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z\"/></svg></button>",
    "</div>"
);

/// Applies the chosen mode on `<html data-theme>` (none for `system`),
/// persists it under the same `tartan-theme` key as tartan-ui and marks the
/// active button with `aria-pressed`.
const THEME_TOGGLE_SCRIPT: &str = r#"<script>
(() => {
  const group = document.querySelector('[data-theme-toggle]');
  if (!group) return;
  const buttons = group.querySelectorAll('[data-theme-mode]');
  const modes = ['system', 'light', 'dark'];
  let mode = 'system';
  try { mode = localStorage.getItem('tartan-theme') || 'system'; } catch (_) {}
  if (!modes.includes(mode)) mode = 'system';
  const apply = () => {
    if (mode === 'system') document.documentElement.removeAttribute('data-theme');
    else document.documentElement.dataset.theme = mode;
    buttons.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.themeMode === mode)));
  };
  group.hidden = false;
  apply();
  buttons.forEach((b) => b.addEventListener('click', () => {
    mode = b.dataset.themeMode;
    try { localStorage.setItem('tartan-theme', mode); } catch (_) {}
    apply();
  }));
})();
</script>"#;

/// The blog when it has at least one published post.
#[cfg(feature = "brick-blog")]
fn published_blog(site: &ProjectSite) -> Option<&crate::bricks::blog::Blog> {
    site.blog.as_ref().filter(|blog| !blog.posts.is_empty())
}

/// Writes `blog/index.html`, one page per published post, and the RSS feed.
///
/// Unpublished posts never reach the output: the loader drops them, and a
/// blog without published posts emits nothing at all.
#[cfg(feature = "brick-blog")]
fn write_blog(site: &ProjectSite, options: &RenderOptions) -> Result<(), RenderError> {
    let Some(blog) = published_blog(site) else {
        return Ok(());
    };
    write_file(
        &options.output_dir.join("blog/index.html"),
        &render_blog_page(
            site,
            &blog.title,
            &site.description,
            &crate::bricks::blog::render::render_index(blog),
            "blog",
            options,
        ),
    )?;
    for post in &blog.posts {
        write_file(
            &options
                .output_dir
                .join("blog")
                .join(&post.slug)
                .join("index.html"),
            &render_blog_page(
                site,
                &post.title,
                &post.description,
                &crate::bricks::blog::render::render_post(blog, post),
                &format!("blog/{}", post.slug),
                options,
            ),
        )?;
    }
    if let Some(feed) = crate::bricks::blog::render::render_feed(site, blog) {
        write_file(&options.output_dir.join("blog/feed.xml"), &feed)?;
    }
    Ok(())
}

/// Renders a blog document inside the site's usual document shell.
#[cfg(feature = "brick-blog")]
fn render_blog_page(
    site: &ProjectSite,
    title: &str,
    description: &str,
    body: &str,
    slug: &str,
    options: &RenderOptions,
) -> String {
    render_document(
        site,
        &Page::new(slug, title).description(description),
        body,
        options,
    )
}

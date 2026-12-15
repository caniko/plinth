use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::config::types::{
    ConfigError, PageConfig, PersonConfig, ProjectConfig, ProjectReferenceConfig, SectionConfig,
    ThemeConfig,
};
use crate::{Asset, NavLink, Page, ProjectSection, ProjectSite, ProjectTheme};
use plinth_person::{ExternalLink, PersonReference, ProjectReference};

#[cfg(feature = "brick-content")]
use crate::bricks::content::config::build_content;

/// Parse a `plinth-project.toml` file at `path` and build a fully resolved [`ProjectSite`].
///
/// Returns a `ProjectSite` with processed assets, navigation, people, projects, and pages,
/// or a `ConfigError` if the file cannot be read, parsed, or contains invalid references.
pub fn load_project_site(path: impl AsRef<Path>) -> Result<ProjectSite, ConfigError> {
    let path = path.as_ref();
    let config = load_project_config(path)?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let mut source_paths = vec![path.to_path_buf()];
    #[cfg(feature = "brick-capability-matrix")]
    for page in &config.pages {
        for section in &page.sections {
            if let SectionConfig::CapabilityMatrix { source, .. } = section {
                source_paths.extend(crate::bricks::capability_matrix::config::watch_paths(
                    base, source,
                ));
            }
        }
    }
    let mut site = build_site(config, path, base)?;
    #[cfg(feature = "brick-widget")]
    for section in site.pages.iter().flat_map(|page| &page.sections) {
        #[allow(irrefutable_let_patterns)]
        if let ProjectSection::Widget(widget) = section
            && !widget.bundle_dir.as_os_str().is_empty()
        {
            source_paths.push(widget.bundle_dir.clone());
        }
    }
    #[cfg(feature = "brick-blog")]
    if let Some(blog) = &site.blog {
        source_paths.push(blog.directory.clone());
        source_paths.extend(blog.files.iter().cloned());
    }
    site.source_paths.append(&mut source_paths);
    Ok(site)
}

/// Collect file-system paths that the project site depends on for live-reload watching.
///
/// Returns the config file path, its parent directory, and resolved paths for all referenced
/// assets and capability-matrix sources, deduplicated and sorted.
pub fn project_watch_paths(path: impl AsRef<Path>) -> Result<Vec<PathBuf>, ConfigError> {
    let path = path.as_ref();
    let config = load_project_config(path)?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let mut paths = vec![path.to_path_buf()];
    if let Some(parent) = path.parent() {
        paths.push(parent.to_path_buf());
    }

    for asset in &config.assets {
        push_watch_path(&mut paths, resolve_path(base, asset.source.clone()));
    }
    if let Some(css) = &config.theme.broker_css {
        push_watch_path(&mut paths, resolve_path(base, css.clone()));
    }
    for page in &config.pages {
        #[allow(unused_variables)]
        for section in &page.sections {
            #[cfg(feature = "brick-widget")]
            #[allow(irrefutable_let_patterns)]
            if let SectionConfig::Widget(widget) = section {
                push_watch_path(&mut paths, resolve_path(base, widget.bundle_dir.clone()));
            }
            #[cfg(feature = "brick-capability-matrix")]
            if let SectionConfig::CapabilityMatrix { source, .. } = section {
                for path in crate::bricks::capability_matrix::config::watch_paths(base, source) {
                    push_watch_path(&mut paths, path);
                }
            }
        }
    }

    paths.sort();
    paths.dedup();
    Ok(paths)
}

fn load_project_config(path: &Path) -> Result<ProjectConfig, ConfigError> {
    let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str::<ProjectConfig>(&raw).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    })
}

/// Reads only the `[theme]` table of a project configuration file.
///
/// Other tables are ignored rather than parsed, so a config that is invalid as
/// a full site configuration (for example one without `[site]`) still yields
/// its theme. Relative `broker_css` paths resolve against the file's directory.
pub fn load_theme(path: &Path) -> Result<ProjectTheme, ConfigError> {
    #[derive(Deserialize)]
    struct ThemeOnly {
        #[serde(default)]
        theme: ThemeConfig,
    }

    let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let config = toml::from_str::<ThemeOnly>(&raw).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    Ok(build_theme(config.theme, base))
}

fn push_watch_path(paths: &mut Vec<PathBuf>, path: PathBuf) {
    if path.is_dir() {
        paths.push(path);
    } else if let Some(parent) = path.parent() {
        paths.push(parent.to_path_buf());
    } else {
        paths.push(path);
    }
}

fn build_site(
    config: ProjectConfig,
    _config_path: &Path,
    base: &Path,
) -> Result<ProjectSite, ConfigError> {
    let mut site = ProjectSite::new(config.site.title, config.site.description);
    site.family = config.family;
    site.base_url = config.site.base_url;
    site.canonical_domain = config.site.canonical_domain;
    site.stylesheets = config.site.stylesheets;
    site.favicon = config.site.favicon;
    site.og_image = config.site.og_image;
    site.footer_note = config.site.footer_note;
    site.primary_person = config.site.primary_person;
    site.theme = build_theme(config.theme, base);
    #[cfg(feature = "brick-company")]
    {
        site.company = config.company;
        site.members = config.members;
        if site.company.is_some() {
            crate::company::apply_theme_defaults(&mut site.theme);
        }
    }
    site.people = config.people.into_iter().map(build_person).collect();
    site.projects = config.projects.into_iter().map(build_project).collect();
    if let Some(primary_person) = &site.primary_person {
        find_person(&site.people, primary_person)?;
    }
    site.nav = config
        .nav
        .into_iter()
        .map(|link| NavLink {
            label: link.label,
            href: link.href,
            primary: link.primary,
        })
        .collect();
    site.footer_links = config
        .footer_links
        .into_iter()
        .map(|link| NavLink {
            label: link.label,
            href: link.href,
            primary: link.primary,
        })
        .collect();

    #[cfg(feature = "brick-blog")]
    if let Some(blog) = config.blog {
        let blog = crate::bricks::blog::load(base, _config_path, &blog);
        // Only advertise the blog once there is something to read.
        if !blog.posts.is_empty()
            && !site
                .nav
                .iter()
                .any(|link| link.href.trim_end_matches('/') == "/blog")
        {
            site.nav.push(NavLink::new(blog.title.clone(), "/blog/"));
        }
        site.blog = Some(blog);
    }

    for asset in config.assets {
        site = site.asset(Asset::new(resolve_path(base, asset.source), asset.target));
    }

    for page in config.pages {
        site.pages.push(build_page(page, base, &site.people)?);
    }

    Ok(site)
}

fn build_theme(config: ThemeConfig, base: &Path) -> ProjectTheme {
    let mut theme = if let Some(ref preset_name) = config.preset {
        crate::preset::resolve_preset(preset_name).unwrap_or_default()
    } else {
        ProjectTheme::default()
    };
    theme.font_family = config.font_family;
    theme.font_url = config.font_url;
    theme.surface_hover = config.surface_hover;
    theme.radius = config.radius;
    theme.max_width = config.max_width;
    theme.hero_surface = config.hero_surface;
    theme.chrome_surface = config.chrome_surface;
    theme.mono_font_family = config.mono_font_family;
    theme.mono_font_url = config.mono_font_url;
    theme.mono_font_preset = config.mono_font_preset;
    theme.broker_css = config.broker_css.map(|path| resolve_path(base, path));
    if config.paper.is_some() {
        theme.paper = config.paper;
    }
    if config.surface.is_some() {
        theme.surface = config.surface;
    }
    if config.ink.is_some() {
        theme.ink = config.ink;
    }
    if config.ink_soft.is_some() {
        theme.ink_soft = config.ink_soft;
    }
    if config.line.is_some() {
        theme.line = config.line;
    }
    if config.accent.is_some() {
        theme.accent = config.accent;
    }
    if config.accent_soft.is_some() {
        theme.accent_soft = config.accent_soft;
    }
    if config.secondary.is_some() {
        theme.secondary = config.secondary;
    }
    if config.warning.is_some() {
        theme.warning = config.warning;
    }
    if config.rust.is_some() {
        theme.rust = config.rust;
    }
    theme
}

fn build_page(
    config: PageConfig,
    base: &Path,
    people: &[PersonReference],
) -> Result<Page, ConfigError> {
    let mut page = Page::new(config.slug, config.title).description(config.description);
    page.scalable_text = config.scalable_text;
    for section in config.sections {
        page = page.section(build_section(section, base, people)?);
    }
    Ok(page)
}

fn build_person(config: PersonConfig) -> PersonReference {
    PersonReference {
        id: config.id,
        name: config.name,
        url: config.url,
        role: config.role,
        avatar_url: config.avatar_url,
        links: config
            .links
            .into_iter()
            .map(|link| ExternalLink::new(link.label, link.href, link.kind))
            .collect(),
    }
}

fn build_project(config: ProjectReferenceConfig) -> ProjectReference {
    ProjectReference {
        title: config.title,
        url: config.url,
        description: config.description,
        source_url: config.source_url,
        demo_url: config.demo_url,
        links: config
            .links
            .into_iter()
            .map(|link| ExternalLink::new(link.label, link.href, link.kind))
            .collect(),
    }
}

#[allow(unreachable_code, unused_variables)]
fn build_section(
    config: SectionConfig,
    base: &Path,
    people: &[PersonReference],
) -> Result<ProjectSection, ConfigError> {
    Ok(match config {
        #[cfg(feature = "brick-widget")]
        SectionConfig::Widget(mut widget) => {
            if !widget.bundle_dir.as_os_str().is_empty() {
                widget.bundle_dir = resolve_path(base, widget.bundle_dir);
            }
            ProjectSection::Widget(widget)
        }
        #[cfg(feature = "brick-nexus-highlights")]
        SectionConfig::NexusHighlights(highlights) => ProjectSection::NexusHighlights(highlights),
        #[cfg(feature = "brick-company")]
        SectionConfig::Mission(section) => {
            ProjectSection::Company(crate::company::CompanySection::Mission(section))
        }
        #[cfg(feature = "brick-company")]
        SectionConfig::Team(section) => {
            ProjectSection::Company(crate::company::CompanySection::Team(section))
        }
        #[cfg(feature = "brick-company")]
        SectionConfig::Testimonials(section) => {
            ProjectSection::Company(crate::company::CompanySection::Testimonials(section))
        }
        #[cfg(feature = "brick-company")]
        SectionConfig::Partnerships(section) => {
            ProjectSection::Company(crate::company::CompanySection::Partnerships(section))
        }
        #[cfg(feature = "brick-company")]
        SectionConfig::Metrics(section) => {
            ProjectSection::Company(crate::company::CompanySection::Metrics(section))
        }
        #[cfg(feature = "brick-company")]
        SectionConfig::CaseStudies(section) => {
            ProjectSection::Company(crate::company::CompanySection::CaseStudies(section))
        }
        #[cfg(feature = "brick-company")]
        SectionConfig::Contact(section) => {
            ProjectSection::Company(crate::company::CompanySection::Contact(section))
        }
        #[cfg(feature = "brick-hero")]
        SectionConfig::Hero {
            layout,
            artwork_src,
            frames,
            secondary_cta_style,
            eyebrow,
            note,
            preview_src,
            preview_mobile_src,
            preview_still,
            preview_alt,
            logo_src,
            title,
            tagline,
            subtitle,
            person,
            ctas,
        } => {
            let mut hero = crate::bricks::hero::config::build_hero(
                logo_src, title, tagline, subtitle, person, ctas,
            );
            hero.layout = layout;
            hero.artwork_src = artwork_src;
            hero.frames = frames;
            hero.secondary_cta_style = secondary_cta_style;
            hero.eyebrow = eyebrow;
            hero.note = note;
            hero.preview_src = preview_src;
            hero.preview_mobile_src = preview_mobile_src;
            hero.preview_still = preview_still;
            hero.preview_alt = preview_alt;
            ProjectSection::Hero(hero)
        }
        #[cfg(feature = "brick-feature-grid")]
        SectionConfig::FeatureGrid {
            columns,
            show_index,
            card_style,
            eyebrow,
            id,
            features,
            heading,
            intro,
        } => {
            let mut grid = crate::bricks::feature_grid::config::build_feature_grid(id, features);
            grid.columns = columns;
            grid.show_index = show_index;
            grid.card_style = card_style;
            grid.heading = heading;
            grid.eyebrow = eyebrow;
            grid.intro = intro;
            ProjectSection::FeatureGrid(grid)
        }
        #[cfg(feature = "brick-install")]
        SectionConfig::Install {
            id,
            heading,
            intro,
            guide_href,
            guide_label,
            platforms,
            primary_routes,
            secondary_routes,
        } => {
            let mut install = crate::bricks::install::config::build_install_section(
                id,
                heading,
                intro,
                guide_href,
                platforms,
                primary_routes,
                secondary_routes,
            );
            install.guide_label = guide_label;
            ProjectSection::Install(install)
        }
        #[cfg(feature = "brick-project-grid")]
        SectionConfig::ProjectGrid { id, heading, intro } => ProjectSection::ProjectGrid(
            crate::bricks::project_grid::config::build_project_grid(id, heading, intro),
        ),
        #[cfg(feature = "brick-person-mention")]
        SectionConfig::PersonMention {
            id,
            heading,
            intro,
            person,
        } => {
            let person = find_person(people, &person)?;
            ProjectSection::PersonMention(
                crate::bricks::person_mention::config::build_person_mention(
                    id, heading, intro, person,
                ),
            )
        }
        #[cfg(feature = "brick-workflow-steps")]
        SectionConfig::WorkflowSteps {
            eyebrow,
            id,
            heading,
            intro,
            scroll_sequence,
            steps,
        } => {
            let mut workflow = crate::bricks::workflow_steps::config::build_workflow_steps(
                id,
                heading,
                intro,
                scroll_sequence,
                steps,
            );
            workflow.eyebrow = eyebrow;
            ProjectSection::WorkflowSteps(workflow)
        }
        #[cfg(feature = "brick-audience-grid")]
        SectionConfig::AudienceGrid {
            id,
            heading,
            intro,
            audiences,
        } => {
            ProjectSection::AudienceGrid(crate::bricks::audience_grid::config::build_audience_grid(
                id, heading, intro, audiences,
            ))
        }
        #[cfg(feature = "brick-trust-panel")]
        SectionConfig::TrustPanel {
            eyebrow,
            id,
            heading,
            intro,
            items,
        } => {
            let mut panel =
                crate::bricks::trust_panel::config::build_trust_panel(id, heading, intro, items);
            panel.eyebrow = eyebrow;
            ProjectSection::TrustPanel(panel)
        }
        #[cfg(feature = "brick-screenshot-grid")]
        SectionConfig::ScreenshotGrid {
            id,
            heading,
            intro,
            scroll_sequence,
            screenshots,
        } => ProjectSection::ScreenshotGrid(
            crate::bricks::screenshot_grid::config::build_screenshot_grid(
                id,
                heading,
                intro,
                scroll_sequence,
                screenshots,
            ),
        ),
        #[cfg(feature = "brick-capability-matrix")]
        SectionConfig::CapabilityMatrix {
            id,
            heading,
            intro_html,
            source,
        } => ProjectSection::CapabilityMatrix(
            crate::bricks::capability_matrix::config::load_capability_matrix(
                id,
                heading,
                intro_html,
                &resolve_path(base, source),
            )?,
        ),
        #[cfg(feature = "brick-comparison")]
        SectionConfig::Comparison {
            id,
            heading,
            intro,
            rows,
        } => ProjectSection::Comparison(crate::bricks::comparison::config::build_comparison(
            id, heading, intro, rows,
        )),
        #[cfg(feature = "brick-content")]
        SectionConfig::Content { id, heading, html } => {
            ProjectSection::Content(build_content(id.unwrap_or_default(), heading, html))
        }
    })
}

fn find_person(people: &[PersonReference], id: &str) -> Result<PersonReference, ConfigError> {
    people
        .iter()
        .find(|person| person.id == id)
        .cloned()
        .ok_or_else(|| ConfigError::UnknownPerson { id: id.to_string() })
}

/// Resolve a potentially-relative path against a base directory.
///
/// Returns the path unchanged if it is absolute, otherwise joins it to `base`.
pub(crate) fn resolve_path(base: &Path, path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        path
    } else {
        base.join(path)
    }
}

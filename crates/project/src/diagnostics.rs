#[cfg(feature = "brick-install")]
use crate::ProjectSection;
use crate::ProjectSite;
use serde::Serialize;

#[cfg(feature = "brick-install")]
pub use crate::bricks::install::{InstallRouteUxFinding, InstallUxReport};

/// The severity level of a validation [`Diagnostic`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// A hard error that prevents site rendering.
    Error,
    /// A non-blocking warning that should be reviewed.
    Warning,
}

/// A single validation finding against the site configuration.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Diagnostic {
    /// Whether this is an error or a warning.
    pub severity: Severity,
    /// Machine-readable error/warning code (e.g. `"install.choice_overload"`).
    pub code: &'static str,
    /// Human-readable description of the issue.
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            code,
            message: message.into(),
        }
    }

    #[cfg(feature = "brick-install")]
    pub(crate) fn warning(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            code,
            message: message.into(),
        }
    }
}

/// A collection of validation diagnostics produced when checking a site.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct DiagnosticReport {
    /// All diagnostics found during validation.
    pub diagnostics: Vec<Diagnostic>,
}

impl DiagnosticReport {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }
}

/// Runs all built-in validation rules against a [`ProjectSite`].
pub fn validate_site(site: &ProjectSite) -> DiagnosticReport {
    check_site(site).report
}

pub(crate) struct CheckedSite {
    pub report: DiagnosticReport,
    #[cfg(feature = "brick-widget")]
    pub widgets: std::collections::BTreeMap<(usize, usize), crate::bricks::widget::Bundle>,
}

pub(crate) fn check_site(site: &ProjectSite) -> CheckedSite {
    let mut report = DiagnosticReport::default();

    for page in &site.pages {
        if unsafe_output_path(&page.slug) {
            report.diagnostics.push(Diagnostic::error(
                "project.page.slug",
                format!("Expected a relative page slug without parent traversal or control characters: {:?}", page.slug),
            ));
        }
    }
    for asset in &site.assets {
        let target = asset.target.trim_start_matches('/');
        if unsafe_output_path(target) || output_components(target).next().is_none() {
            report.diagnostics.push(Diagnostic::error(
                "project.asset.target",
                format!("Unsafe asset output target: {:?}", asset.target),
            ));
        }
    }
    validate_theme(site, &mut report);
    if let Some(family) = &site.family {
        validate_family(site, family, &mut report);
    }
    for page in &site.pages {
        #[cfg(feature = "brick-feature-grid")]
        validate_feature_cards(site, page, &mut report);
        #[cfg(feature = "brick-hero")]
        for section in &page.sections {
            match section {
                crate::ProjectSection::Hero(hero) if !hero.frames.is_empty() => {
                    validate_frames(site, &page.slug, hero, &mut report);
                }
                crate::ProjectSection::Hero(hero)
                    if hero.artwork_src.as_deref().is_some_and(|src| {
                        !crate::bricks::interactive::safe_url(src, &["http", "https"], false)
                    }) =>
                {
                    report.diagnostics.push(Diagnostic::error(
                        "hero.artwork_src",
                        "Hero artwork must use an HTTP(S) or root-relative URL.",
                    ));
                }
                _ => {}
            }
        }
    }

    #[cfg(feature = "brick-company")]
    crate::company::validate(site, &mut report);

    #[cfg(feature = "brick-blog")]
    crate::bricks::blog::validate(site, &mut report);

    #[cfg(feature = "brick-install")]
    for page in &site.pages {
        for section in &page.sections {
            #[allow(irrefutable_let_patterns)]
            if let ProjectSection::Install(install) = section {
                crate::bricks::install::validate_install_section(install, &mut report);
            }
        }
    }

    #[cfg(feature = "brick-widget")]
    let widgets = check_widgets(site, &mut report);
    #[cfg(feature = "brick-nexus-highlights")]
    for page in &site.pages {
        for section in &page.sections {
            #[allow(irrefutable_let_patterns)]
            if let crate::ProjectSection::NexusHighlights(section) = section {
                report.diagnostics.extend(section.validate().map(|message| {
                    Diagnostic::error(
                        "nexus_highlights.config",
                        format!("{} on {}: {message}", section.id, page.slug),
                    )
                }));
            }
        }
    }
    #[cfg(any(
        feature = "brick-hero",
        feature = "brick-widget",
        feature = "brick-nexus-highlights"
    ))]
    {
        #[cfg(feature = "brick-company")]
        let is_company = site.company.is_some();
        #[cfg(not(feature = "brick-company"))]
        let is_company = false;
        if !is_company {
            validate_section_outputs(site, &mut report);
            #[cfg(any(feature = "brick-widget", feature = "brick-nexus-highlights"))]
            validate_project_sections(site, &mut report);
        }
    }
    CheckedSite {
        report,
        #[cfg(feature = "brick-widget")]
        widgets,
    }
}

fn local_asset(site: &ProjectSite, src: &str) -> bool {
    src.starts_with('/')
        && !src.contains(['?', '#'])
        && crate::bricks::interactive::safe_url(src, &[], false)
        && site.assets.iter().any(|asset| {
            asset.target.trim_start_matches('/') == &src[1..] && asset.source.is_file()
        })
}

fn valid_link(link: &crate::SiteLink) -> bool {
    !link.label.trim().is_empty()
        && crate::bricks::interactive::safe_url(&link.href, &["https"], false)
}

fn validate_family(site: &ProjectSite, family: &crate::SiteFamily, report: &mut DiagnosticReport) {
    if family.name.trim().is_empty()
        || !crate::bricks::interactive::safe_url(&family.href, &["https"], false)
        || family.links.is_empty()
    {
        report.diagnostics.push(Diagnostic::error(
            "family.links",
            "Expected a family name, HTTPS or root-relative href and at least one link.",
        ));
    }
    if let Some(src) = &family.mark_src
        && !local_asset(site, src)
    {
        report.diagnostics.push(Diagnostic::error(
            "family.mark_src",
            format!("Expected a root-relative asset for family.mark_src: {src}"),
        ));
    }
    let origin = crate::render::family::origin(site);
    let mut destinations = std::collections::HashSet::new();
    for (index, link) in family.links.iter().enumerate() {
        if !valid_link(link)
            || !destinations.insert(crate::render::family::destination(
                origin.as_deref(),
                &link.href,
            ))
        {
            report.diagnostics.push(Diagnostic::error(
                "family.links",
                format!("family.links[{index}] requires a label and a unique HTTPS or root-relative href: {}", link.href),
            ));
        }
    }
}

#[cfg(feature = "brick-hero")]
fn validate_frames(
    site: &ProjectSite,
    slug: &str,
    hero: &crate::Hero,
    report: &mut DiagnosticReport,
) {
    let mut error = |message: String| {
        report.diagnostics.push(Diagnostic::error(
            "hero.frames",
            format!("Hero on {slug}: {message}"),
        ));
    };
    if hero.frames.len() < 2 {
        error("frames requires at least two figures.".into());
    }
    if hero.artwork_src.is_some()
        || hero.preview_src.is_some()
        || hero.preview_mobile_src.is_some()
        || hero.preview_still.is_some()
        || !hero.preview_alt.is_empty()
    {
        error("frames cannot be combined with artwork_src or preview fields.".into());
    }
    let origin = crate::render::family::origin(site);
    let mut labels = std::collections::HashSet::new();
    let mut destinations = std::collections::HashSet::new();
    for (index, frame) in hero.frames.iter().enumerate() {
        let label = frame.label.trim();
        if label.is_empty() || !labels.insert(label) {
            error(format!(
                "frames[{index}].label must be nonempty and unique."
            ));
        }
        for (field, text) in [("alt", &frame.alt), ("caption", &frame.caption)] {
            if text.trim().is_empty() {
                error(format!("frames[{index}].{field} must not be blank."));
            }
        }
        if !local_asset(site, &frame.src) {
            error(format!(
                "frames[{index}].src must reference a local asset: {}",
                frame.src
            ));
        }
        if let Some(action) = &frame.action
            && (!valid_link(action)
                || !destinations.insert(crate::render::family::destination(
                    origin.as_deref(),
                    &action.href,
                )))
        {
            error(format!(
                "frames[{index}].action requires a label and a unique HTTPS or root-relative href."
            ));
        }
    }
}

fn validate_theme(site: &ProjectSite, report: &mut DiagnosticReport) {
    let theme = &site.theme;
    let mut error = |field, message: &str| {
        report.diagnostics.push(Diagnostic::error(
            "project.theme",
            format!("{field}: {message}"),
        ));
    };
    for (field, value) in [("radius", &theme.radius), ("max_width", &theme.max_width)] {
        if value.as_deref().is_some_and(|value| !css_length(value)) {
            error(field, "expected a nonnegative CSS length.");
        }
    }
    if theme
        .surface_hover
        .as_deref()
        .is_some_and(|color| !css_color(color))
    {
        error("surface_hover", "expected a safe CSS color.");
    }
    if let Some(surface) = &theme.hero_surface {
        if surface
            .colors()
            .iter()
            .any(|(_, color)| color.as_deref().is_some_and(|color| !css_color(color)))
        {
            error("hero_surface", "expected safe CSS colors.");
        }
        if surface
            .grid_size
            .as_deref()
            .is_some_and(|size| !css_length(size))
        {
            error(
                "hero_surface",
                "grid_size must be a nonnegative CSS length.",
            );
        }
    }
    if let Some(surface) = &theme.chrome_surface
        && surface
            .colors()
            .iter()
            .any(|(_, color)| color.as_deref().is_some_and(|color| !css_color(color)))
    {
        error("chrome_surface", "expected safe CSS colors.");
    }
    if theme.mono_font_family.is_some() != theme.mono_font_url.is_some() {
        error(
            "mono_font_family",
            "configure mono_font_family and mono_font_url together.",
        );
    }
    if theme.mono_font_preset.is_some()
        && (theme.mono_font_family.is_some() || theme.mono_font_url.is_some())
    {
        error(
            "mono_font_preset",
            "cannot combine a preset with a custom mono font.",
        );
    }
    if theme
        .mono_font_family
        .as_deref()
        .is_some_and(|family| family.trim().is_empty() || family.chars().any(char::is_control))
        || theme.mono_font_url.as_deref().is_some_and(|url| {
            !crate::bricks::interactive::safe_url(url, &["http", "https"], false)
        })
    {
        error(
            "mono_font_family",
            "expected a nonblank family and an HTTP(S) or root-relative font URL.",
        );
    }
    if theme.mono_font_preset.is_some() {
        let pages: Vec<_> = site.pages.iter().map(crate::Page::output_path).collect();
        for (path, _) in crate::render::MONO_FONT_ASSETS {
            for target in site
                .assets
                .iter()
                .map(|asset| asset.target.as_str())
                .chain(pages.iter().map(String::as_str))
            {
                if output_paths_overlap(path, target) {
                    error(
                        "mono_font_preset",
                        &format!("colliding output paths: {path} and {target}."),
                    );
                }
            }
        }
    }
}

pub(crate) fn css_length(value: &str) -> bool {
    let value = value.trim();
    let unit = value.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    let number = &value[..value.len() - unit.len()];
    number.parse::<f64>().is_ok_and(|n| {
        n.is_finite()
            && (n == 0.0 && unit.is_empty()
                || matches!(
                    unit,
                    "px" | "rem" | "em" | "ch" | "vw" | "vh" | "vmin" | "vmax"
                ))
    })
}

// Permit CSS color syntax but not delimiters, comments, escapes, or resource URLs.
pub(crate) fn css_color(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty()
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"# -+.,%()/".contains(&c))
    {
        return false;
    }
    let mut depth = 0u32;
    for part in value.split_inclusive(['(', ')']) {
        if let Some(name) = part.strip_suffix('(') {
            let function = name
                .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                .next()
                .unwrap_or("");
            if !matches!(
                function.to_ascii_lowercase().as_str(),
                "rgb"
                    | "rgba"
                    | "hsl"
                    | "hsla"
                    | "hwb"
                    | "lab"
                    | "lch"
                    | "oklab"
                    | "oklch"
                    | "color"
                    | "color-mix"
                    | "light-dark"
                    | "var"
                    | "calc"
            ) {
                return false;
            }
            depth += 1;
        } else if part.ends_with(')') {
            let Some(next) = depth.checked_sub(1) else {
                return false;
            };
            depth = next;
        }
    }
    depth == 0
}

#[cfg(feature = "brick-feature-grid")]
fn validate_feature_cards(_site: &ProjectSite, page: &crate::Page, report: &mut DiagnosticReport) {
    #[cfg(feature = "brick-company")]
    let company = _site.company.is_some();
    #[cfg(not(feature = "brick-company"))]
    let company = false;
    let mut ids = std::collections::HashSet::from(RESERVED_IDS);
    if !company {
        ids.extend(page.sections.iter().filter_map(crate::ProjectSection::id));
    }
    for section in &page.sections {
        #[allow(irrefutable_let_patterns)]
        let crate::ProjectSection::FeatureGrid(grid) = section else {
            continue;
        };
        if grid
            .columns
            .is_some_and(|columns| !(1..=4).contains(&columns))
        {
            report.diagnostics.push(Diagnostic::error(
                "feature_grid.columns",
                format!("Expected 1 to 4 columns on {}.", page.slug),
            ));
        }
        for action in grid.features.iter().filter_map(|card| card.action.as_ref()) {
            if !safe_action_href(&action.href) {
                report.diagnostics.push(Diagnostic::error(
                    "feature_grid.action",
                    format!(
                        "Unsupported feature action URL on {}: {}",
                        page.slug, action.href
                    ),
                ));
            }
        }
        if !company {
            for id in grid.features.iter().filter_map(|card| card.id.as_deref()) {
                if !identifier(id) || !ids.insert(id) {
                    report.diagnostics.push(Diagnostic::error(
                        "feature_grid.id",
                        format!("Invalid or duplicate page ID on {}: {id}", page.slug),
                    ));
                }
            }
        }
    }
}

#[cfg(feature = "brick-feature-grid")]
fn safe_action_href(href: &str) -> bool {
    let href = href.trim();
    if href.is_empty() || href.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    if href.starts_with("mailto:") || href.starts_with("tel:") {
        return true;
    }
    crate::bricks::interactive::safe_url(href, &["http", "https"], true)
}

#[cfg(feature = "brick-widget")]
fn check_widgets(
    site: &ProjectSite,
    report: &mut DiagnosticReport,
) -> std::collections::BTreeMap<(usize, usize), crate::bricks::widget::Bundle> {
    use crate::{ProjectSection, bricks::widget::Bundle};

    let mut bundles = std::collections::BTreeMap::new();
    for (page_index, page) in site.pages.iter().enumerate() {
        for (section_index, section) in page.sections.iter().enumerate() {
            #[allow(irrefutable_let_patterns)]
            if let ProjectSection::Widget(widget) = section {
                let mut error = |code, message| {
                    report.diagnostics.push(Diagnostic::error(
                        code,
                        format!("Widget {} on {}: {message}", widget.id, page.slug),
                    ));
                };
                for message in widget.validate_presentation() {
                    error("widget.config", message.to_owned());
                }
                match Bundle::load(widget) {
                    Ok(bundle) => {
                        bundles.insert((page_index, section_index), bundle);
                    }
                    Err(cause) => error("widget.bundle", format!("{cause:#}")),
                }
            }
        }
    }
    bundles
}

#[cfg(any(feature = "brick-widget", feature = "brick-nexus-highlights"))]
fn validate_project_sections(site: &ProjectSite, report: &mut DiagnosticReport) {
    for page in &site.pages {
        let mut ids = std::collections::HashSet::from(RESERVED_IDS);
        let section_ids = |interactive| {
            page.sections
                .iter()
                .filter(move |section| section.is_interactive() == interactive)
                .filter_map(crate::ProjectSection::id)
        };
        ids.extend(section_ids(false));
        for id in section_ids(true) {
            if !identifier(id) || !ids.insert(id) {
                report.diagnostics.push(Diagnostic::error(
                    "project.section.id",
                    format!("Invalid or duplicate page ID on {}: {id}", page.slug),
                ));
            }
        }
    }
}

#[cfg(any(
    feature = "brick-hero",
    feature = "brick-widget",
    feature = "brick-nexus-highlights"
))]
fn validate_section_outputs(site: &ProjectSite, report: &mut DiagnosticReport) {
    let paths = site.section_output_paths();
    if paths.is_empty() {
        return;
    }
    let pages: Vec<_> = site.pages.iter().map(|page| page.output_path()).collect();
    for path in paths {
        for target in site
            .assets
            .iter()
            .map(|asset| asset.target.as_str())
            .chain(pages.iter().map(String::as_str))
        {
            if output_paths_overlap(&path, target) {
                report.diagnostics.push(Diagnostic::error(
                    "project.output.collision",
                    format!("Colliding generated section output: {path} and {target}"),
                ));
            }
        }
    }
}

fn output_components(path: &str) -> impl Iterator<Item = &str> {
    path.split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
}

fn unsafe_output_path(path: &str) -> bool {
    path.starts_with('/')
        || path.contains('\\')
        || matches!(path.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic())
        || path.chars().any(char::is_control)
        || output_components(path).any(|part| part == "..")
}

#[cfg(any(
    feature = "brick-company",
    feature = "brick-feature-grid",
    feature = "brick-widget",
    feature = "brick-nexus-highlights"
))]
pub(crate) const RESERVED_IDS: [&str; 2] = ["main-content", "company-navigation"];

#[cfg(any(
    feature = "brick-company",
    feature = "brick-feature-grid",
    feature = "brick-widget",
    feature = "brick-nexus-highlights"
))]
pub(crate) fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

pub(crate) fn output_paths_overlap(path: &str, other: &str) -> bool {
    // Either path can be a prefix; zip stops at the end of the shorter one.
    output_components(path)
        .zip(output_components(other))
        .all(|(left, right)| left == right)
}

/// Produces a UX-focused report on the install section of a site, if one
/// exists.
///
/// Returns `None` when the site has no install section.
#[cfg(feature = "brick-install")]
pub fn install_ux_report(site: &ProjectSite) -> Option<InstallUxReport> {
    site.pages
        .iter()
        .flat_map(|page| &page.sections)
        .find_map(|section| match section {
            ProjectSection::Install(install) => {
                Some(crate::bricks::install::build_install_ux_report(install))
            }
            _ => None,
        })
}

/// Validates the site and returns `Ok(())` only when there are no errors.
///
/// Warnings alone do not cause this to fail — only [`Severity::Error`]
/// diagnostics are blocking.
pub fn assert_valid(site: &ProjectSite) -> Result<(), DiagnosticReport> {
    let report = validate_site(site);
    if report.has_errors() {
        Err(report)
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[cfg(feature = "brick-install")]
mod tests {
    use crate::{
        InstallRoute, InstallSection, Page, ProjectSection, ProjectSite, assert_valid,
        install_ux_report, validate_site,
    };

    fn site_with_install(install: InstallSection) -> ProjectSite {
        ProjectSite::new("example", "example site")
            .page(Page::new("index", "example").section(ProjectSection::Install(install)))
    }

    #[test]
    fn rejects_choice_overload_and_missing_recommendation() {
        let install = InstallSection {
            id: "install".into(),
            heading: "Install".into(),
            intro: String::new(),
            guide_href: "/docs/install.html".into(),
            guide_label: None,
            platforms: Vec::new(),
            primary_routes: (0..5)
                .map(|idx| InstallRoute::new(format!("Route {idx}"), "Users", "#"))
                .collect(),
            secondary_routes: Vec::new(),
        };

        let report = validate_site(&site_with_install(install));
        let codes: Vec<_> = report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert!(codes.contains(&"install.choice_overload"));
        assert!(codes.contains(&"install.no_recommended_route"));
    }

    #[test]
    fn rejects_overloaded_route_and_misleading_label() {
        let install = InstallSection {
            id: "install".into(),
            heading: "Install".into(),
            intro: String::new(),
            guide_href: "/docs/install.html".into(),
            guide_label: None,
            platforms: Vec::new(),
            primary_routes: vec![
                InstallRoute::new("Install now", "Desktop users", "/docs/install.html#linux")
                    .command("one\ntwo\nthree")
                    .recommended(),
            ],
            secondary_routes: Vec::new(),
        };

        let report = validate_site(&site_with_install(install));
        let codes: Vec<_> = report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert!(codes.contains(&"install.overloaded_route"));
        assert!(codes.contains(&"install.misleading_cta"));
    }

    #[test]
    fn accepts_guided_install_section() {
        let install = InstallSection {
            id: "install".into(),
            heading: "Install".into(),
            intro: String::new(),
            guide_href: "/docs/install.html".into(),
            guide_label: None,
            platforms: Vec::new(),
            primary_routes: vec![
                InstallRoute::new("Linux desktop", "GUI users", "/docs/install.html#flatpak")
                    .command("flatpak install flathub com.example.App")
                    .recommended(),
                InstallRoute::new("macOS", "Homebrew users", "/docs/install.html#homebrew")
                    .command("brew install example"),
            ],
            secondary_routes: vec![InstallRoute::new(
                "Build from source",
                "Developers",
                "/docs/install.html#build-from-source",
            )],
        };

        assert!(assert_valid(&site_with_install(install)).is_ok());
    }

    #[test]
    fn claimed_platforms_need_tagged_routes() {
        use crate::{Platform, render_install_fragment};
        let all = [Platform::Linux, Platform::Macos, Platform::Windows];
        let route = |label: &str, platforms: &[Platform]| {
            InstallRoute::new(label, "Desktop", format!("/docs/install.html#{label}"))
                .platforms(platforms)
        };
        let mut install = InstallSection {
            id: "install".into(),
            heading: "Install".into(),
            intro: String::new(),
            guide_href: "/docs/install.html".into(),
            guide_label: None,
            platforms: all.to_vec(),
            primary_routes: vec![
                route("linux", &[Platform::Linux])
                    .command("curl -LO app.tar.gz")
                    .recommended(),
                route("windows", &[Platform::Windows]),
            ],
            secondary_routes: vec![InstallRoute::new(
                "source",
                "Developers",
                "/docs/install.html#source",
            )],
        };

        let codes = |install: &InstallSection| {
            validate_site(&site_with_install(install.clone()))
                .diagnostics
                .into_iter()
                .map(|diagnostic| diagnostic.code)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            codes(&install),
            ["install.missing_platform_route", "install.untagged_route"]
        );

        install.secondary_routes = vec![route("source", &all)];
        assert!(codes(&install).is_empty());
        assert!(
            render_install_fragment(&install).contains(r#"data-platforms="linux macos windows""#)
        );

        install.platforms = Vec::new();
        assert!(
            codes(&install)
                .iter()
                .all(|code| *code == "install.undeclared_platform")
        );
    }

    #[test]
    fn reports_install_ux_facts() {
        let install = InstallSection {
            id: "install".into(),
            heading: "Install".into(),
            intro: String::new(),
            guide_href: "/docs/install.html".into(),
            guide_label: None,
            platforms: Vec::new(),
            primary_routes: vec![
                InstallRoute::new("Linux desktop", "GUI users", "/docs/install.html#flatpak")
                    .command("flatpak install flathub com.example.App")
                    .recommended(),
                InstallRoute::new("Loose docs", "Docs", "/docs/install.html"),
            ],
            secondary_routes: Vec::new(),
        };

        let report = install_ux_report(&site_with_install(install)).unwrap();
        assert_eq!(report.primary_route_count, 2);
        assert_eq!(report.recommended_routes, vec!["Linux desktop"]);
        assert_eq!(report.routes_missing_anchors, vec!["Loose docs"]);
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.code == "install.route_without_anchor")
        );
    }
}

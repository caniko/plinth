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
    #[cfg(any(feature = "brick-widget", feature = "brick-nexus-highlights"))]
    {
        #[cfg(feature = "brick-company")]
        let is_company = site.company.is_some();
        #[cfg(not(feature = "brick-company"))]
        let is_company = false;
        if !is_company {
            validate_project_sections(site, &mut report);
        }
    }
    CheckedSite {
        report,
        #[cfg(feature = "brick-widget")]
        widgets,
    }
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
    let pages: Vec<_> = site.pages.iter().map(|page| page.output_path()).collect();
    for path in site.section_output_paths() {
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
    feature = "brick-widget",
    feature = "brick-nexus-highlights"
))]
pub(crate) const RESERVED_IDS: [&str; 2] = ["main-content", "company-navigation"];

#[cfg(any(
    feature = "brick-company",
    feature = "brick-widget",
    feature = "brick-nexus-highlights"
))]
pub(crate) fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

#[cfg(any(
    feature = "brick-company",
    feature = "brick-widget",
    feature = "brick-nexus-highlights"
))]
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

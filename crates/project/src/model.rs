use std::path::PathBuf;

use plinth_person::{PersonReference, ProjectReference};

#[cfg(feature = "brick-audience-grid")]
use crate::bricks::audience_grid::AudienceGrid;
#[cfg(feature = "brick-capability-matrix")]
use crate::bricks::capability_matrix::CapabilityMatrix;
#[cfg(feature = "brick-comparison")]
use crate::bricks::comparison::ComparisonSection;
#[cfg(feature = "brick-content")]
use crate::bricks::content::ContentSection;
#[cfg(feature = "brick-custom")]
use crate::bricks::custom::CustomSection;
#[cfg(feature = "brick-feature-grid")]
use crate::bricks::feature_grid::FeatureGrid;
#[cfg(feature = "brick-hero")]
use crate::bricks::hero::Hero;
#[cfg(feature = "brick-install")]
use crate::bricks::install::InstallSection;
#[cfg(feature = "brick-person-mention")]
use crate::bricks::person_mention::PersonMention;
#[cfg(feature = "brick-project-grid")]
use crate::bricks::project_grid::ProjectGrid;
#[cfg(feature = "brick-screenshot-grid")]
use crate::bricks::screenshot_grid::ScreenshotGrid;
#[cfg(feature = "brick-trust-panel")]
use crate::bricks::trust_panel::TrustPanel;
#[cfg(feature = "brick-workflow-steps")]
use crate::bricks::workflow_steps::WorkflowSteps;

/// A labeled destination shared by family directories and hero figures.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteLink {
    pub label: String,
    pub href: String,
}

/// Parent identity and ordered directory for a group of related sites.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteFamily {
    pub name: String,
    pub href: String,
    pub mark_src: Option<String>,
    pub links: Vec<SiteLink>,
}

/// The complete configuration for a project landing site.
///
/// `ProjectSite` holds all metadata, pages, assets, navigation, people, and
/// theme information needed to render a static HTML site.
#[derive(Clone, Default)]
pub struct ProjectSite {
    /// Authoring inputs retained by the loader to protect them during output cleanup.
    pub source_paths: Vec<PathBuf>,
    /// Optional parent brand and footer directory.
    pub family: Option<SiteFamily>,
    /// Optional company presentation, including branding and ambient motion.
    #[cfg(feature = "brick-company")]
    pub company: Option<crate::company::CompanyProfile>,
    /// Optional blog posts loaded from `[blog]` in the site config.
    #[cfg(feature = "brick-blog")]
    pub blog: Option<crate::bricks::blog::Blog>,
    /// Company members referenced by team sections.
    #[cfg(feature = "brick-company")]
    pub members: Vec<crate::company::Member>,
    /// Site title, shown in the browser tab and nav bar.
    pub title: String,
    /// Short description, used in the `<meta name="description">` fallback.
    pub description: String,
    /// Base URL (e.g. `https://example.com/`) used for absolute links.
    pub base_url: String,
    /// Optional canonical domain (e.g. `example.com`) for absolute sitemap
    /// URLs and the GitHub Pages `CNAME` file.
    pub canonical_domain: Option<String>,
    /// Extra stylesheet URLs, linked after the built-in `/style.css`.
    pub stylesheets: Vec<String>,
    /// Favicon URL (`<link rel="icon">`).
    pub favicon: Option<String>,
    /// Social preview image; also enables Open Graph and Twitter meta.
    pub og_image: Option<String>,
    /// Links displayed in the top navigation bar.
    pub nav: Vec<NavLink>,
    /// Content pages, each rendered to a separate HTML file.
    pub pages: Vec<Page>,
    /// Static files (images, fonts, etc.) copied verbatim during render.
    pub assets: Vec<Asset>,
    /// Text displayed in the site footer.
    pub footer_note: String,
    /// Links displayed in the footer alongside the footer note.
    pub footer_links: Vec<NavLink>,
    /// People referenced in person-mention bricks.
    pub people: Vec<PersonReference>,
    /// Related project references displayed on the site.
    pub projects: Vec<ProjectReference>,
    /// The ID of the primary person (must match a `PersonReference.id`).
    pub primary_person: Option<String>,
    /// CSS custom-property colour theme.
    pub theme: ProjectTheme,
}

impl ProjectSite {
    #[must_use]
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn page(mut self, page: Page) -> Self {
        self.pages.push(page);
        self
    }

    #[must_use]
    pub fn asset(mut self, asset: Asset) -> Self {
        self.assets.push(asset);
        self
    }
}

/// CSS custom-property colour theme for the site.
///
/// Each field is an optional CSS colour value (e.g. `"#fff"`).  When `None`
/// the corresponding custom property is omitted from the stylesheet.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectTheme {
    /// Optional font family name; the renderer quotes it as a CSS string.
    pub font_family: Option<String>,
    /// Optional variable WOFF2 font URL, paired with `font_family`.
    pub font_url: Option<String>,
    /// `--pp-paper` — main background colour.
    pub paper: Option<String>,
    /// `--pp-surface` — card / surface background colour.
    pub surface: Option<String>,
    pub surface_hover: Option<String>,
    pub radius: Option<String>,
    pub max_width: Option<String>,
    pub hero_surface: Option<crate::HeroSurfaceConfig>,
    pub chrome_surface: Option<crate::SurfaceConfig>,
    pub mono_font_family: Option<String>,
    pub mono_font_url: Option<String>,
    pub mono_font_preset: Option<crate::MonoFontPreset>,
    /// `--pp-ink` — primary text colour.
    pub ink: Option<String>,
    /// `--pp-ink-soft` — secondary / muted text colour.
    pub ink_soft: Option<String>,
    /// `--pp-line` — border / divider colour.
    pub line: Option<String>,
    /// `--pp-accent` — primary accent / link colour.
    pub accent: Option<String>,
    /// `--pp-accent-soft` — muted accent colour.
    pub accent_soft: Option<String>,
    /// `--pp-secondary` — secondary brand colour.
    pub secondary: Option<String>,
    /// `--pp-warning` — warning / destructive colour.
    pub warning: Option<String>,
    /// `--pp-rust` — rust / code-themed accent.
    pub rust: Option<String>,
    /// Absolute path to a nix-theme-broker web stylesheet. When set, the
    /// renderer copies it to `/broker-theme.css`, links it before `style.css`,
    /// aliases `--pp-*` to `--tb-*` (the colour fields above become fallbacks)
    /// and adds the system/light/dark toggle to the nav.
    pub broker_css: Option<PathBuf>,
}

/// A single navigation link with a visible label and destination URL.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavLink {
    /// Accent treatment for an explicit navigation entry action.
    pub primary: bool,
    /// Human-readable link text.
    pub label: String,
    /// Link target URL.
    pub href: String,
}

impl NavLink {
    #[must_use]
    pub fn new(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
            primary: false,
        }
    }

    /// Mark this link as the navigation entry action.
    #[must_use]
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
}

/// A static file to copy from the source tree into the output directory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Asset {
    /// Absolute or relative path to the source file on disk.
    pub source: PathBuf,
    /// Target path in the output directory (e.g. `"/images/logo.svg"`).
    pub target: String,
}

impl Asset {
    #[must_use]
    pub fn new(source: impl Into<PathBuf>, target: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
        }
    }
}

/// A page within the project site, rendered to `{slug}/index.html`.
#[derive(Clone)]
pub struct Page {
    /// URL slug (e.g. `"about"` produces `/about/`).  Use `"index"` for the
    /// home page.
    pub slug: String,
    /// Page title, shown in the browser tab and `<title>` element.
    pub title: String,
    /// Page-level description for `<meta name="description">`.
    pub description: String,
    /// Ordered list of content bricks that make up the page body.
    pub sections: Vec<ProjectSection>,
    /// Opt in to browser-relative root sizing and compact scalable landing allocations.
    pub scalable_text: bool,
}

impl Page {
    #[must_use]
    pub fn new(slug: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            slug: slug.into(),
            title: title.into(),
            description: String::new(),
            sections: Vec::new(),
            scalable_text: false,
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    #[must_use]
    pub fn section(mut self, section: ProjectSection) -> Self {
        self.sections.push(section);
        self
    }

    pub fn output_path(&self) -> String {
        if self.slug.is_empty() || self.slug == "index" {
            "index.html".into()
        } else {
            format!("{}/index.html", self.slug)
        }
    }
}

/// A single content brick on a page.
///
/// Each variant corresponds to a feature-gated brick type.  Only variants
/// whose feature is enabled are available at compile time.
#[derive(Clone)]
pub enum ProjectSection {
    #[cfg(feature = "brick-widget")]
    Widget(crate::bricks::widget::Widget),
    #[cfg(feature = "brick-nexus-highlights")]
    NexusHighlights(crate::bricks::nexus_highlights::NexusHighlights),
    #[cfg(feature = "brick-company")]
    Company(crate::company::CompanySection),
    #[cfg(feature = "brick-hero")]
    Hero(Hero),
    #[cfg(feature = "brick-feature-grid")]
    FeatureGrid(FeatureGrid),
    #[cfg(feature = "brick-install")]
    Install(InstallSection),
    #[cfg(feature = "brick-person-mention")]
    PersonMention(PersonMention),
    #[cfg(feature = "brick-project-grid")]
    ProjectGrid(ProjectGrid),
    #[cfg(feature = "brick-workflow-steps")]
    WorkflowSteps(WorkflowSteps),
    #[cfg(feature = "brick-audience-grid")]
    AudienceGrid(AudienceGrid),
    #[cfg(feature = "brick-trust-panel")]
    TrustPanel(TrustPanel),
    #[cfg(feature = "brick-screenshot-grid")]
    ScreenshotGrid(ScreenshotGrid),
    #[cfg(feature = "brick-capability-matrix")]
    CapabilityMatrix(CapabilityMatrix),
    #[cfg(feature = "brick-comparison")]
    Comparison(ComparisonSection),
    #[cfg(feature = "brick-content")]
    Content(ContentSection),
    #[cfg(feature = "brick-custom")]
    Custom(CustomSection),
}

impl ProjectSection {
    #[cfg(any(feature = "brick-widget", feature = "brick-nexus-highlights"))]
    pub(crate) fn is_interactive(&self) -> bool {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "brick-widget")]
            Self::Widget(_) => true,
            #[cfg(feature = "brick-nexus-highlights")]
            Self::NexusHighlights(_) => true,
            _ => false,
        }
    }

    #[cfg(any(
        feature = "brick-company",
        feature = "brick-feature-grid",
        feature = "brick-widget",
        feature = "brick-nexus-highlights"
    ))]
    pub(crate) fn id(&self) -> Option<&str> {
        match self {
            #[cfg(feature = "brick-widget")]
            Self::Widget(s) => Some(&s.id),
            #[cfg(feature = "brick-nexus-highlights")]
            Self::NexusHighlights(s) => Some(&s.id),
            #[cfg(feature = "brick-company")]
            Self::Company(s) => Some(s.id()),
            #[cfg(feature = "brick-feature-grid")]
            Self::FeatureGrid(s) => s.id.as_deref(),
            #[cfg(feature = "brick-install")]
            Self::Install(s) => Some(&s.id),
            #[cfg(feature = "brick-person-mention")]
            Self::PersonMention(s) => s.id.as_deref(),
            #[cfg(feature = "brick-project-grid")]
            Self::ProjectGrid(s) => s.id.as_deref(),
            #[cfg(feature = "brick-workflow-steps")]
            Self::WorkflowSteps(s) => s.id.as_deref(),
            #[cfg(feature = "brick-audience-grid")]
            Self::AudienceGrid(s) => s.id.as_deref(),
            #[cfg(feature = "brick-trust-panel")]
            Self::TrustPanel(s) => s.id.as_deref(),
            #[cfg(feature = "brick-screenshot-grid")]
            Self::ScreenshotGrid(s) => Some(&s.id),
            #[cfg(feature = "brick-capability-matrix")]
            Self::CapabilityMatrix(s) => Some(&s.id),
            #[cfg(feature = "brick-comparison")]
            Self::Comparison(s) => s.id.as_deref(),
            #[cfg(feature = "brick-content")]
            Self::Content(s) => (!s.id.is_empty()).then_some(s.id.as_str()),
            #[cfg(feature = "brick-hero")]
            Self::Hero(_) => None,
            #[cfg(feature = "brick-custom")]
            Self::Custom(_) => None,
        }
    }

    pub(crate) fn module_asset(&self) -> Option<(&'static str, &'static str)> {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "brick-hero")]
            Self::Hero(hero) if !hero.frames.is_empty() => Some(crate::bricks::hero::MODULE),
            #[cfg(feature = "brick-widget")]
            Self::Widget(_) => Some(crate::bricks::widget::MODULE),
            #[cfg(feature = "brick-nexus-highlights")]
            Self::NexusHighlights(_) => Some(crate::bricks::nexus_highlights::MODULE),
            _ => None,
        }
    }
}

impl ProjectSite {
    pub(crate) fn section_assets(&self) -> std::collections::BTreeMap<&'static str, &'static str> {
        self.pages
            .iter()
            .flat_map(|page| {
                page.sections
                    .iter()
                    .filter_map(ProjectSection::module_asset)
            })
            .collect()
    }

    #[cfg(any(
        feature = "brick-company",
        feature = "brick-hero",
        feature = "brick-widget",
        feature = "brick-nexus-highlights"
    ))]
    pub(crate) fn section_output_paths(&self) -> std::collections::BTreeSet<String> {
        #[allow(unused_mut)]
        let mut paths: std::collections::BTreeSet<_> = self
            .section_assets()
            .into_keys()
            .map(str::to_owned)
            .collect();
        #[cfg(feature = "brick-widget")]
        for section in self.pages.iter().flat_map(|page| &page.sections) {
            #[allow(irrefutable_let_patterns)]
            if let ProjectSection::Widget(widget) = section {
                paths.insert(widget.output_path());
            }
        }
        paths
    }
}

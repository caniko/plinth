use std::path::PathBuf;

use serde::Deserialize;

#[cfg(feature = "brick-audience-grid")]
use crate::bricks::audience_grid::config::AudienceConfig;
#[cfg(feature = "brick-comparison")]
use crate::bricks::comparison::config::ComparisonRowConfig;
#[cfg(feature = "brick-feature-grid")]
use crate::bricks::feature_grid::config::FeatureConfig;
#[cfg(feature = "brick-hero")]
use crate::bricks::hero::config::CtaConfig;
#[cfg(feature = "brick-install")]
use crate::bricks::install::config::InstallRouteConfig;
#[cfg(feature = "brick-screenshot-grid")]
use crate::bricks::screenshot_grid::config::ScreenshotConfig;
#[cfg(feature = "brick-trust-panel")]
use crate::bricks::trust_panel::config::TrustItemConfig;
#[cfg(feature = "brick-workflow-steps")]
use crate::bricks::workflow_steps::config::WorkflowStepConfig;
use plinth_person::LinkKind;

/// Top-level project-site configuration parsed from `plinth-project.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    #[cfg(feature = "brick-company")]
    #[serde(default)]
    pub company: Option<crate::company::CompanyProfile>,
    #[cfg(feature = "brick-company")]
    #[serde(default)]
    pub members: Vec<crate::company::Member>,
    pub site: SiteConfig,
    pub family: Option<crate::SiteFamily>,
    #[serde(default)]
    pub theme: ThemeConfig,
    #[serde(default)]
    pub nav: Vec<LinkConfig>,
    #[serde(default)]
    pub footer_links: Vec<LinkConfig>,
    #[serde(default)]
    pub assets: Vec<AssetConfig>,
    #[serde(default)]
    pub pages: Vec<PageConfig>,
    #[serde(default)]
    pub people: Vec<PersonConfig>,
    #[serde(default)]
    pub projects: Vec<ProjectReferenceConfig>,
    #[cfg(feature = "brick-blog")]
    #[serde(default)]
    pub blog: Option<crate::bricks::blog::BlogConfig>,
}

/// Optional color overrides for the project site's CSS custom properties.
///
/// When `preset` is set it provides baseline colours for every field;
/// explicit per-field values override the preset.  Unknown preset names
/// are a no-op (all fields stay `None` unless explicitly set).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeConfig {
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_url: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub paper: Option<String>,
    #[serde(default)]
    pub surface: Option<String>,
    pub surface_hover: Option<String>,
    pub radius: Option<String>,
    pub max_width: Option<String>,
    pub hero_surface: Option<HeroSurfaceConfig>,
    pub chrome_surface: Option<SurfaceConfig>,
    pub mono_font_family: Option<String>,
    pub mono_font_url: Option<String>,
    pub mono_font_preset: Option<MonoFontPreset>,
    #[serde(default)]
    pub ink: Option<String>,
    #[serde(default)]
    pub ink_soft: Option<String>,
    #[serde(default)]
    pub line: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub accent_soft: Option<String>,
    #[serde(default)]
    pub secondary: Option<String>,
    #[serde(default)]
    pub warning: Option<String>,
    #[serde(default)]
    pub rust: Option<String>,
    /// Path (relative to the config file) to a nix-theme-broker web stylesheet.
    /// When set, the generator copies it into the site, links it before
    /// `style.css`, aliases `--pp-*` to `--tb-*` and shows a theme toggle.
    #[serde(default)]
    pub broker_css: Option<PathBuf>,
}

/// Optional color overrides scoped to the site chrome.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SurfaceConfig {
    pub background: Option<String>,
    pub surface: Option<String>,
    pub surface_hover: Option<String>,
    pub ink: Option<String>,
    pub ink_soft: Option<String>,
    pub line: Option<String>,
    pub accent: Option<String>,
    pub accent_soft: Option<String>,
}

impl SurfaceConfig {
    pub(crate) fn colors(&self) -> [(&'static str, &Option<String>); 8] {
        [
            ("background", &self.background),
            ("surface", &self.surface),
            ("surface-hover", &self.surface_hover),
            ("ink", &self.ink),
            ("ink-soft", &self.ink_soft),
            ("line", &self.line),
            ("accent", &self.accent),
            ("accent-soft", &self.accent_soft),
        ]
    }
}

/// Optional color and grid overrides scoped to an editorial hero.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HeroSurfaceConfig {
    pub background: Option<String>,
    pub surface: Option<String>,
    pub surface_hover: Option<String>,
    pub ink: Option<String>,
    pub ink_soft: Option<String>,
    pub line: Option<String>,
    pub accent: Option<String>,
    pub accent_soft: Option<String>,
    pub accent_highlight: Option<String>,
    pub accent_core: Option<String>,
    pub grid_color: Option<String>,
    pub grid_size: Option<String>,
}

impl HeroSurfaceConfig {
    pub(crate) fn colors(&self) -> [(&'static str, &Option<String>); 11] {
        [
            ("background", &self.background),
            ("surface", &self.surface),
            ("surface-hover", &self.surface_hover),
            ("ink", &self.ink),
            ("ink-soft", &self.ink_soft),
            ("line", &self.line),
            ("accent", &self.accent),
            ("accent-soft", &self.accent_soft),
            ("accent-highlight", &self.accent_highlight),
            ("accent-core", &self.accent_core),
            ("grid-color", &self.grid_color),
        ]
    }
}

/// Built-in, locally served monospace font.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum MonoFontPreset {
    IbmPlexMono,
}

/// Required site-wide metadata: title, description, base URL, and optional footer/person settings.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteConfig {
    pub title: String,
    pub description: String,
    #[serde(default = "default_base_url")]
    pub base_url: String,
    /// Optional canonical domain (e.g. `example.com`) used for absolute
    /// sitemap URLs and the GitHub Pages `CNAME` file.
    #[serde(default)]
    pub canonical_domain: Option<String>,
    /// Extra stylesheet URLs linked after the built-in `/style.css`.
    #[serde(default)]
    pub stylesheets: Vec<String>,
    /// Favicon URL (`<link rel="icon">`).
    #[serde(default)]
    pub favicon: Option<String>,
    /// Social preview image; enables Open Graph and Twitter meta.
    #[serde(default)]
    pub og_image: Option<String>,
    #[serde(default)]
    pub footer_note: String,
    #[serde(default)]
    pub primary_person: Option<String>,
}

/// A single navigation or footer link with a label and URL.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkConfig {
    #[serde(default)]
    pub primary: bool,
    pub label: String,
    #[serde(alias = "path")]
    pub href: String,
}

/// A static file copied from `source` to `target` during site build.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetConfig {
    pub source: PathBuf,
    pub target: String,
}

/// A person referenced in the site, with optional role, avatar, and social links.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub links: Vec<PersonLinkConfig>,
}

/// A single external link associated with a person (e.g. GitHub, Mastodon).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonLinkConfig {
    pub label: String,
    pub href: String,
    #[serde(default)]
    pub kind: LinkKind,
}

/// A link to an external project with optional source and demo URLs.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectReferenceConfig {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub demo_url: Option<String>,
    #[serde(default)]
    pub links: Vec<PersonLinkConfig>,
}

/// A site page with a slug, title, optional description, and a list of content sections.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageConfig {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Honor browser text preferences with compact, root-relative landing typography.
    #[serde(default)]
    pub scalable_text: bool,
    #[serde(default)]
    pub sections: Vec<SectionConfig>,
}

/// A tagged-union section type within a page, dispatched by the `type` field.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SectionConfig {
    #[cfg(feature = "brick-widget")]
    Widget(crate::bricks::widget::Widget),
    #[cfg(feature = "brick-nexus-highlights")]
    NexusHighlights(crate::bricks::nexus_highlights::NexusHighlights),
    #[cfg(feature = "brick-company")]
    Mission(crate::company::Mission),
    #[cfg(feature = "brick-company")]
    Team(crate::company::Team),
    #[cfg(feature = "brick-company")]
    Testimonials(crate::company::Testimonials),
    #[cfg(feature = "brick-company")]
    Partnerships(crate::company::Partnerships),
    #[cfg(feature = "brick-company")]
    Metrics(crate::company::Metrics),
    #[cfg(feature = "brick-company")]
    CaseStudies(crate::company::CaseStudies),
    #[cfg(feature = "brick-company")]
    Contact(crate::company::Contact),
    #[cfg(feature = "brick-hero")]
    Hero {
        #[serde(default)]
        layout: crate::bricks::hero::HeroLayout,
        artwork_src: Option<String>,
        #[serde(default)]
        frames: Vec<crate::HeroFrame>,
        #[serde(default)]
        secondary_cta_style: crate::bricks::hero::SecondaryCtaStyle,
        #[serde(default)]
        eyebrow: Option<String>,
        #[serde(default)]
        note: Option<String>,
        #[serde(default)]
        preview_src: Option<String>,
        #[serde(default)]
        preview_mobile_src: Option<String>,
        #[serde(default)]
        preview_still: Option<String>,
        #[serde(default)]
        preview_alt: String,
        #[serde(default)]
        logo_src: Option<String>,
        title: String,
        tagline: String,
        subtitle: String,
        #[serde(default)]
        person: Option<String>,
        #[serde(default)]
        ctas: Vec<CtaConfig>,
    },
    #[cfg(feature = "brick-feature-grid")]
    FeatureGrid {
        columns: Option<u8>,
        show_index: Option<bool>,
        #[serde(default)]
        card_style: crate::bricks::feature_grid::FeatureCardStyle,
        #[serde(default)]
        eyebrow: Option<String>,
        #[serde(default)]
        heading: Option<String>,
        #[serde(default)]
        intro: String,
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        features: Vec<FeatureConfig>,
    },
    #[cfg(feature = "brick-install")]
    Install {
        id: String,
        heading: String,
        intro: String,
        guide_href: String,
        #[serde(default)]
        guide_label: Option<String>,
        #[serde(default)]
        platforms: Vec<crate::bricks::install::Platform>,
        #[serde(default)]
        primary_routes: Vec<InstallRouteConfig>,
        #[serde(default)]
        secondary_routes: Vec<InstallRouteConfig>,
    },
    #[cfg(feature = "brick-person-mention")]
    PersonMention {
        #[serde(default)]
        id: Option<String>,
        heading: String,
        intro: String,
        person: String,
    },
    #[cfg(feature = "brick-project-grid")]
    ProjectGrid {
        #[serde(default)]
        id: Option<String>,
        heading: String,
        intro: String,
    },
    #[cfg(feature = "brick-workflow-steps")]
    WorkflowSteps {
        #[serde(default)]
        eyebrow: Option<String>,
        #[serde(default)]
        id: Option<String>,
        heading: String,
        intro: String,
        #[serde(default)]
        scroll_sequence: bool,
        #[serde(default)]
        steps: Vec<WorkflowStepConfig>,
    },
    #[cfg(feature = "brick-audience-grid")]
    AudienceGrid {
        #[serde(default)]
        id: Option<String>,
        heading: String,
        intro: String,
        #[serde(default)]
        audiences: Vec<AudienceConfig>,
    },
    #[cfg(feature = "brick-trust-panel")]
    TrustPanel {
        #[serde(default)]
        eyebrow: Option<String>,
        #[serde(default)]
        id: Option<String>,
        heading: String,
        intro: String,
        #[serde(default)]
        items: Vec<TrustItemConfig>,
    },
    #[cfg(feature = "brick-screenshot-grid")]
    ScreenshotGrid {
        id: String,
        heading: String,
        intro: String,
        #[serde(default)]
        scroll_sequence: bool,
        #[serde(default)]
        screenshots: Vec<ScreenshotConfig>,
    },
    #[cfg(feature = "brick-capability-matrix")]
    CapabilityMatrix {
        id: String,
        heading: String,
        intro_html: String,
        source: PathBuf,
    },
    #[cfg(feature = "brick-comparison")]
    Comparison {
        #[serde(default)]
        id: Option<String>,
        heading: String,
        intro: String,
        #[serde(default)]
        rows: Vec<ComparisonRowConfig>,
    },
    #[cfg(feature = "brick-content")]
    Content {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        heading: Option<String>,
        html: String,
    },
}

/// Errors that can occur when loading or validating a project-site configuration file.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The configuration file could not be read from disk.
    #[error("failed to read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The configuration file could not be parsed as valid TOML.
    #[error("failed to parse {path}: {source}")]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    /// A referenced capability-matrix CSV file could not be read.
    #[error("failed to read capability matrix {path}: {source}")]
    MatrixRead {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A capability-matrix CSV file could not be parsed.
    #[error("failed to parse capability matrix {path}: {source}")]
    MatrixParse {
        path: PathBuf,
        source: toml::de::Error,
    },
    /// A `person` field in a section references an `id` not listed in `[people]`.
    #[error("unknown person reference `{id}`")]
    UnknownPerson { id: String },
}

fn default_base_url() -> String {
    "/".into()
}

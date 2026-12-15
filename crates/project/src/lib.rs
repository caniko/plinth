//! Static project-site primitives, rendering, development serving, and UX guardrails.

pub mod bricks;
#[cfg(feature = "brick-company")]
pub mod company;
pub mod config;
pub mod dev;
mod diagnostics;
mod model;
mod preset;
mod render;

#[cfg(feature = "brick-audience-grid")]
pub use bricks::audience_grid::{Audience, AudienceGrid};
#[cfg(feature = "brick-blog")]
pub use bricks::blog::{Blog, BlogConfig, BlogPost};
#[cfg(feature = "brick-capability-matrix")]
pub use bricks::capability_matrix::{Capability, CapabilityMatrix};
#[cfg(feature = "brick-comparison")]
pub use bricks::comparison::{ComparisonRow, ComparisonSection};
#[cfg(feature = "brick-content")]
pub use bricks::content::ContentSection;
#[cfg(feature = "brick-custom")]
pub use bricks::custom::CustomSection;
#[cfg(feature = "brick-feature-grid")]
pub use bricks::feature_grid::{Feature, FeatureAction, FeatureGrid};
#[cfg(feature = "brick-hero")]
pub use bricks::hero::{Cta, Hero, HeroFrame};
#[cfg(feature = "brick-install")]
pub use bricks::install::{InstallRoute, InstallSection, Platform, render_install_fragment};
#[cfg(feature = "brick-person-mention")]
pub use bricks::person_mention::PersonMention;
#[cfg(feature = "brick-project-grid")]
pub use bricks::project_grid::ProjectGrid;
#[cfg(feature = "brick-screenshot-grid")]
pub use bricks::screenshot_grid::{Screenshot, ScreenshotGrid};
#[cfg(feature = "brick-trust-panel")]
pub use bricks::trust_panel::{TrustItem, TrustPanel};
#[cfg(feature = "brick-workflow-steps")]
pub use bricks::workflow_steps::{WorkflowStep, WorkflowSteps};
pub use config::{
    HeroSurfaceConfig, MonoFontPreset, ProjectConfig, SurfaceConfig, load_project_site, load_theme,
    project_watch_paths,
};
pub use diagnostics::{Diagnostic, DiagnosticReport, Severity, assert_valid, validate_site};
#[cfg(feature = "brick-install")]
pub use diagnostics::{InstallRouteUxFinding, InstallUxReport, install_ux_report};
pub use model::{
    Asset, NavLink, Page, ProjectSection, ProjectSite, ProjectTheme, SiteFamily, SiteLink,
};
pub use plinth_person::{ExternalLink, LinkKind, PersonReference, ProjectReference};
#[cfg(feature = "brick-hero")]
pub use render::render_inline_text;
pub use render::{
    RenderError, RenderOptions, render_static, resolve_output_path, theme_styles,
    validate_output_directory,
};

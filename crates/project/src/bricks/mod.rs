//! Project brick system — modular, optional page elements for static project sites.

/// Trait implemented by every project page-element brick.
///
/// Each brick is a self-contained renderable section (hero, feature grid,
/// install panel, etc.) that can be registered via [`enabled_bricks()`]
/// and composed into a project landing page.
pub trait ProjectBrick: Send + Sync + 'static {
    /// Unique identifier for this project brick.
    ///
    /// Must match the snake_case name used in feature flags and the
    /// project config `sections` array (e.g. `"hero"`, `"feature_grid"`).
    fn name(&self) -> &'static str;
}

#[cfg(feature = "brick-audience-grid")]
pub mod audience_grid;
#[cfg(feature = "brick-blog")]
pub mod blog;
#[cfg(feature = "brick-capability-matrix")]
pub mod capability_matrix;
#[cfg(feature = "brick-comparison")]
pub mod comparison;
#[cfg(feature = "brick-content")]
pub mod content;
#[cfg(feature = "brick-custom")]
pub mod custom;
#[cfg(feature = "brick-feature-grid")]
pub mod feature_grid;
#[cfg(feature = "brick-hero")]
pub mod hero;
#[cfg(feature = "brick-install")]
pub mod install;
#[cfg(any(feature = "brick-widget", feature = "brick-nexus-highlights"))]
mod interactive;
#[cfg(feature = "brick-nexus-highlights")]
pub mod nexus_highlights;
#[cfg(feature = "brick-person-mention")]
pub mod person_mention;
#[cfg(feature = "brick-project-grid")]
pub mod project_grid;
#[cfg(feature = "brick-screenshot-grid")]
pub mod screenshot_grid;
#[cfg(feature = "brick-trust-panel")]
pub mod trust_panel;
#[cfg(feature = "brick-widget")]
pub mod widget;
#[cfg(feature = "brick-workflow-steps")]
pub mod workflow_steps;

/// Collect all enabled project bricks for composition and diagnostics.
///
/// Iterates all feature-gated brick modules and pushes each registered
/// brick struct into a `Vec<Box<dyn ProjectBrick>>`.  Bricks whose
/// Cargo feature flags are disabled are omitted at compile time.
#[allow(clippy::vec_init_then_push)]
#[allow(unused_mut)]
pub fn enabled_bricks() -> Vec<Box<dyn ProjectBrick>> {
    let mut bricks: Vec<Box<dyn ProjectBrick>> = Vec::new();

    #[cfg(feature = "brick-company")]
    for name in crate::company::SECTION_NAMES {
        bricks.push(Box::new(crate::company::CompanyBrick(name)));
    }

    #[cfg(feature = "brick-hero")]
    bricks.push(Box::new(hero::HeroBrick));

    #[cfg(feature = "brick-feature-grid")]
    bricks.push(Box::new(feature_grid::FeatureGridBrick));

    #[cfg(feature = "brick-install")]
    bricks.push(Box::new(install::InstallBrick));

    #[cfg(feature = "brick-screenshot-grid")]
    bricks.push(Box::new(screenshot_grid::ScreenshotGridBrick));

    #[cfg(feature = "brick-capability-matrix")]
    bricks.push(Box::new(capability_matrix::CapabilityMatrixBrick));

    #[cfg(feature = "brick-comparison")]
    bricks.push(Box::new(comparison::ComparisonBrick));

    #[cfg(feature = "brick-custom")]
    bricks.push(Box::new(custom::CustomBrick));

    #[cfg(feature = "brick-person-mention")]
    bricks.push(Box::new(person_mention::PersonMentionBrick));

    #[cfg(feature = "brick-project-grid")]
    bricks.push(Box::new(project_grid::ProjectGridBrick));

    #[cfg(feature = "brick-workflow-steps")]
    bricks.push(Box::new(workflow_steps::WorkflowStepsBrick));

    #[cfg(feature = "brick-audience-grid")]
    bricks.push(Box::new(audience_grid::AudienceGridBrick));

    #[cfg(feature = "brick-content")]
    bricks.push(Box::new(content::ContentBrick));

    #[cfg(feature = "brick-trust-panel")]
    bricks.push(Box::new(trust_panel::TrustPanelBrick));

    #[cfg(feature = "brick-blog")]
    bricks.push(Box::new(blog::BlogBrick));

    #[cfg(feature = "brick-widget")]
    bricks.push(Box::new(widget::WidgetBrick));
    #[cfg(feature = "brick-nexus-highlights")]
    bricks.push(Box::new(nexus_highlights::NexusHighlightsBrick));

    bricks
}

#[cfg(test)]
mod tests {
    use super::enabled_bricks;

    #[test]
    fn registry_lists_enabled_project_bricks() {
        let names = enabled_bricks()
            .into_iter()
            .map(|brick| brick.name())
            .collect::<Vec<_>>();

        #[cfg(feature = "brick-company")]
        for name in crate::company::SECTION_NAMES {
            assert!(names.contains(name));
        }

        #[cfg(feature = "brick-hero")]
        assert!(names.contains(&"hero"));
        #[cfg(feature = "brick-feature-grid")]
        assert!(names.contains(&"feature_grid"));
        #[cfg(feature = "brick-install")]
        assert!(names.contains(&"install"));
        #[cfg(feature = "brick-screenshot-grid")]
        assert!(names.contains(&"screenshot_grid"));
        #[cfg(feature = "brick-capability-matrix")]
        assert!(names.contains(&"capability_matrix"));
        #[cfg(feature = "brick-comparison")]
        assert!(names.contains(&"comparison"));
        #[cfg(feature = "brick-content")]
        assert!(names.contains(&"content"));
        #[cfg(feature = "brick-custom")]
        assert!(names.contains(&"custom"));
        #[cfg(feature = "brick-person-mention")]
        assert!(names.contains(&"person_mention"));
        #[cfg(feature = "brick-project-grid")]
        assert!(names.contains(&"project_grid"));
        #[cfg(feature = "brick-workflow-steps")]
        assert!(names.contains(&"workflow_steps"));
        #[cfg(feature = "brick-audience-grid")]
        assert!(names.contains(&"audience_grid"));
        #[cfg(feature = "brick-trust-panel")]
        assert!(names.contains(&"trust_panel"));
        #[cfg(feature = "brick-blog")]
        assert!(names.contains(&"blog"));
        #[cfg(feature = "brick-widget")]
        assert!(names.contains(&"widget"));
        #[cfg(feature = "brick-nexus-highlights")]
        assert!(names.contains(&"nexus_highlights"));

        #[cfg(not(any(
            feature = "brick-hero",
            feature = "brick-feature-grid",
            feature = "brick-install",
            feature = "brick-screenshot-grid",
            feature = "brick-capability-matrix",
            feature = "brick-comparison",
            feature = "brick-content",
            feature = "brick-custom",
            feature = "brick-person-mention",
            feature = "brick-project-grid",
            feature = "brick-workflow-steps",
            feature = "brick-audience-grid",
            feature = "brick-trust-panel",
            feature = "brick-company",
            feature = "brick-blog",
            feature = "brick-widget",
            feature = "brick-nexus-highlights",
        )))]
        assert!(names.is_empty());
    }
}

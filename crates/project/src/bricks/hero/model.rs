/// A single call-to-action button in the hero section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cta {
    /// Button label text.
    pub label: String,
    /// Link destination URL.
    pub href: String,
    /// When `true`, renders with the `btn-primary` CSS class.
    pub primary: bool,
}

impl Cta {
    /// Create a primary (accent) CTA button.
    #[must_use]
    pub fn primary(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
            primary: true,
        }
    }

    /// Create a secondary (outline) CTA button.
    #[must_use]
    pub fn secondary(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
            primary: false,
        }
    }
}

/// A full-size local image, its selector label and the evidence it illustrates.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroFrame {
    pub label: String,
    pub src: String,
    pub alt: String,
    pub caption: String,
    pub action: Option<crate::SiteLink>,
}

/// Model for the page hero section.
///
/// Rendered as `<section class="hero">` with optional logo,
/// title (`<h1>`), tagline, subtitle, byline, and action buttons.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Hero {
    pub layout: HeroLayout,
    /// Decorative artwork URL for the editorial layout.
    pub artwork_src: Option<String>,
    /// Selectable figures instead of a single preview or decorative artwork.
    pub frames: Vec<HeroFrame>,
    pub secondary_cta_style: SecondaryCtaStyle,
    /// Optional short category label above the heading.
    pub eyebrow: Option<String>,
    /// Optional supporting copy below the actions.
    pub note: Option<String>,
    /// An illustrative preview places the hero in a responsive two-column layout.
    pub preview_src: Option<String>,
    /// Optional narrow-screen composition of the same illustration.
    pub preview_mobile_src: Option<String>,
    /// Optional still shown instead of `preview_src` under `prefers-reduced-motion`.
    pub preview_still: Option<String>,
    /// Accessible description of the preview image.
    pub preview_alt: String,
    /// Optional URL for the hero logo image (`<img class="hero-logo">`).
    pub logo_src: Option<String>,
    /// Hero title (`<h1>`).
    pub title: String,
    /// Tagline text (`<p class="tagline">`).
    pub tagline: String,
    /// Subtitle text (`<p class="subtitle">`).
    pub subtitle: String,
    /// Optional person identifier for the byline (`<p class="hero-byline">`).
    pub person: Option<String>,
    /// Call-to-action buttons displayed in `<div class="hero-actions">`.
    pub ctas: Vec<Cta>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroLayout {
    #[default]
    Default,
    Editorial,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecondaryCtaStyle {
    #[default]
    Default,
    Underline,
}

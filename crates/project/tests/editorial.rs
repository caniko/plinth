#![cfg(all(
    feature = "brick-company",
    feature = "brick-hero",
    feature = "brick-feature-grid",
    feature = "brick-nexus-highlights"
))]

use std::fs;

use plinth_project::{RenderOptions, load_project_site, render_static, validate_site};

const EDITORIAL: &str = include_str!("../../../website/company-examples/editorial.toml");

fn load(config: &str) -> plinth_project::ProjectSite {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("editorial.toml");
    fs::write(&path, config).unwrap();
    load_project_site(&path).unwrap()
}

#[test]
fn renders_editorial_materials_without_requiring_javascript() {
    let site = load(EDITORIAL);
    let dir = tempfile::tempdir().unwrap();
    render_static(&site, &RenderOptions::new(dir.path())).unwrap();
    let html = fs::read_to_string(dir.path().join("index.html")).unwrap();
    for marker in [
        "data-nav-breakpoint=\"900\"",
        "company-header--sticky company-header--translucent company-header--outline",
        "<h1>Observe carefully.<br>\nRecord openly.</h1>",
        "company-action-underline\" href=\"#archive\"",
        "<svg class=\"pp-orbital-fallback\"",
        "class=\"company-orbital-canvas\" aria-hidden=\"true\" data-parallax-factor=\"0.15\"",
        "<script type=\"module\" src=\"/orbital.mjs\">",
        "features--editorial",
        "--pp-feature-columns:3",
        "id=\"transect\"",
        "feature-index--visible",
        "pp-nexus-banner",
        "pp-nexus-badge\">Public record",
        "data-plinth-nexus-highlights",
        "aria-live=\"polite\"",
    ] {
        assert!(html.contains(marker), "{marker}");
    }
    assert!(!html.contains("data-orbital-ready"));
    assert!(dir.path().join("orbital.mjs").is_file());
    let methods = fs::read_to_string(dir.path().join("methods/index.html")).unwrap();
    assert!(!methods.contains("orbital.mjs"));

    let css = fs::read_to_string(dir.path().join("style.css")).unwrap();
    for token in [
        "--pp-surface-hover:#e1ddce",
        "--pp-radius:0px",
        "--pp-max-width:1200px",
        "--pp-hero-background:#17233b",
        "--pp-hero-surface:#1c2b47",
        "--pp-hero-surface-hover:#233654",
        "--pp-hero-ink:#faf7ed",
        "--pp-hero-ink-soft:#c2cee0",
        "--pp-hero-line:#576e96",
        "--pp-hero-accent:#a7d6ff",
        "--pp-hero-accent-soft:#314d6c",
        "--pp-hero-accent-highlight:#c7e7ff",
        "--pp-hero-accent-core:#f8f2d6",
        "--pp-hero-grid-color:rgb(167 214 255 / 9%)",
        "--pp-hero-grid-size:32px",
        "--pp-chrome-background:#111b30",
        "--pc-header-height:72px",
        "@media (max-width: 899px)",
        "@media (min-width: 900px)",
        "--pp-font-mono:\"IBM Plex Mono\"",
    ] {
        assert!(css.contains(token), "{token}");
    }
    for (weight, name) in [(400, "regular"), (500, "medium")] {
        let path = format!("fonts/plinth-ibm-plex-mono-{name}.woff2");
        assert!(
            fs::read(dir.path().join(&path))
                .unwrap()
                .starts_with(b"wOF2")
        );
        assert!(css.contains(&format!(
            "url(\"/{path}\") format(\"woff2\");font-weight:{weight}"
        )));
    }
    assert!(dir.path().join("fonts/IBMPlexMono-LICENSE.txt").is_file());
}

#[test]
fn disabled_canvas_keeps_custom_artwork_and_custom_mono_needs_no_preset_assets() {
    let raw = EDITORIAL
        .replace(
            "motif = \"orbital_canvas\"",
            "motif = \"orbital_canvas\"\nenabled = false",
        )
        .replace(
            "layout = \"editorial\"",
            "layout = \"editorial\"\nartwork_src = \"/art.svg\"",
        )
        .replace(
            "mono_font_preset = \"ibm-plex-mono\"",
            "mono_font_family = \"Shelf Mono\"\nmono_font_url = \"/shelf.woff2\"",
        )
        .replace("show_index = true", "show_index = false");
    let dir = tempfile::tempdir().unwrap();
    render_static(&load(&raw), &RenderOptions::new(dir.path())).unwrap();
    let html = fs::read_to_string(dir.path().join("index.html")).unwrap();
    assert!(html.contains("class=\"pp-orbital-fallback\" src=\"/art.svg\""));
    assert!(!html.contains("orbital.mjs"));
    assert!(!html.contains("feature-index"));
    assert!(!dir.path().join("orbital.mjs").exists());
    assert!(
        !dir.path()
            .join("fonts/plinth-ibm-plex-mono-regular.woff2")
            .exists()
    );
    let css = fs::read_to_string(dir.path().join("style.css")).unwrap();
    assert!(css.contains("font-family:\"Shelf Mono\";src:url(\"/shelf.woff2\")"));
}

#[test]
fn rejects_unsafe_or_conflicting_editorial_configuration() {
    for (from, to, expected) in [
        (
            "mobile_breakpoint_px = 900",
            "mobile_breakpoint_px = 599",
            "mobile_breakpoint_px",
        ),
        (
            "mobile_breakpoint_px = 900",
            "mobile_breakpoint_px = 1201",
            "mobile_breakpoint_px",
        ),
        (
            "parallax_factor = 0.15",
            "parallax_factor = 0.26",
            "parallax_factor",
        ),
        (
            "parallax_factor = 0.15",
            "parallax_factor = -0.01",
            "parallax_factor",
        ),
        (
            "parallax_factor = 0.15",
            "parallax_factor = nan",
            "parallax_factor",
        ),
        (
            "mono_font_preset = \"ibm-plex-mono\"",
            "mono_font_family = \"Shelf Mono\"",
            "configure mono_font_family and mono_font_url together",
        ),
        (
            "mono_font_preset = \"ibm-plex-mono\"",
            "mono_font_preset = \"ibm-plex-mono\"\nmono_font_family = \"Shelf Mono\"\nmono_font_url = \"/mono.woff2\"",
            "cannot combine",
        ),
        (
            "id = \"transect\"",
            "id = \"instruments\"",
            "duplicate page ID",
        ),
        ("id = \"transect\"", "id = \"ledger\"", "duplicate page ID"),
        (
            "id = \"transect\"",
            "id = \"bad id\"",
            "Invalid or duplicate page ID",
        ),
        ("columns = 3", "columns = 0", "1 to 4 columns"),
        ("columns = 3", "columns = 5", "1 to 4 columns"),
        ("radius = \"0px\"", "radius = \"0px; color: red\"", "radius"),
        ("height = \"72px\"", "height = \"-2px\"", "Header height"),
        ("grid_size = \"32px\"", "grid_size = \"auto\"", "grid_size"),
        (
            "background = \"#17233b\"",
            "background = \"url(/payload)\"",
            "hero_surface",
        ),
        (
            "layout = \"editorial\"",
            "layout = \"editorial\"\nartwork_src = \"javascript:alert(1)\"",
            "Hero artwork",
        ),
        (
            "[[nav]]",
            "[[assets]]\nsource = 'missing'\ntarget = 'fonts/plinth-ibm-plex-mono-medium.woff2'\n[[nav]]",
            "colliding output paths",
        ),
        (
            "[[nav]]",
            "[[assets]]\nsource = 'missing'\ntarget = 'orbital.mjs'\n[[nav]]",
            "Colliding output path: orbital.mjs",
        ),
    ] {
        let report = validate_site(&load(&EDITORIAL.replacen(from, to, 1)));
        assert!(report.has_errors());
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.message.contains(expected)),
            "{expected}: {report:?}"
        );
    }
}

#[test]
fn existing_company_defaults_do_not_stage_editorial_assets() {
    let site = load(
        include_str!("../src/company/starter.toml")
            .replace("__TITLE__", "\"Example\"")
            .replace("__DESCRIPTION__", "\"Built plainly\"")
            .as_str(),
    );
    let dir = tempfile::tempdir().unwrap();
    render_static(&site, &RenderOptions::new(dir.path())).unwrap();
    let html = fs::read_to_string(dir.path().join("index.html")).unwrap();
    assert!(html.contains("data-nav-breakpoint=\"760\""));
    assert!(html.contains("<header class=\"company-header\">"));
    assert!(html.contains("class=\"company-art company-art-contour\""));
    assert!(!html.contains("hero--editorial"));
    assert!(!dir.path().join("orbital.mjs").exists());
    assert!(!dir.path().join("fonts/IBMPlexMono-LICENSE.txt").exists());
}

#[test]
fn default_hero_keeps_plain_title_and_chrome_surface_rejects_hero_only_fields() {
    let legacy = load(
        r#"
[site]
title = "Legacy project"
description = "Legacy description"

[[pages]]
slug = "index"
title = "Home"

[[pages.sections]]
type = "hero"
title = "First\nSecond"
tagline = "Tagline"
subtitle = ""
"#,
    );
    let dir = tempfile::tempdir().unwrap();
    render_static(&legacy, &RenderOptions::new(dir.path())).unwrap();
    let html = fs::read_to_string(dir.path().join("index.html")).unwrap();
    assert!(html.contains("<h1>First\nSecond</h1>"));
    assert!(!html.contains("<h1>First<br>"));

    let bad_chrome = EDITORIAL.replacen(
        "[theme.chrome_surface]",
        "[theme.chrome_surface]\ngrid_size = \"32px\"",
        1,
    );
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("bad-chrome.toml");
    fs::write(&path, bad_chrome).unwrap();
    let Err(err) = load_project_site(&path) else {
        panic!("expected chrome_surface to reject hero-only grid_size");
    };
    let err = err.to_string();
    assert!(err.contains("unknown field `grid_size`"), "{err}");

    for bad_href in ["javascript:alert(1)", r"/\evil.example", "/%5cevil.example"] {
        let bad_action = EDITORIAL.replacen(
            "action = { label = \"Read the sampling methods\", href = \"#archive\" }",
            &format!("action = {{ label = \"Read the sampling methods\", href = '{bad_href}' }}"),
            1,
        );
        let report = validate_site(&load(&bad_action));
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.code == "feature_grid.action"),
            "{bad_href}: {report:?}"
        );
    }

    let company_css = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/company/style.css"),
    )
    .unwrap();
    assert!(
        company_css.contains(".company-hero:not(.hero--editorial) h1 { white-space: pre-line; }")
    );
}

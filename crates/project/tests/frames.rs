#![cfg(feature = "brick-hero")]

use std::fs;

use plinth_project::{
    Asset, ProjectSection, ProjectSite, RenderOptions, load_project_site, render_static,
    validate_site,
};

fn project() -> ProjectSite {
    load_project_site("tests/frames/project.toml").unwrap()
}

fn render(site: &ProjectSite) -> tempfile::TempDir {
    let out = tempfile::tempdir().unwrap();
    render_static(site, &RenderOptions::new(out.path())).unwrap();
    out
}

fn rejects(site: &ProjectSite, code: &str, field: &str) {
    let report = validate_site(site);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == code && d.message.contains(field)),
        "{code} {field}: {report:?}"
    );
    assert!(report.has_errors());
}

#[test]
fn static_figures_are_complete_and_only_their_document_loads_the_module() {
    let mut site = project();
    site.family.as_mut().unwrap().links[1].href = "https://FoLiO.example.org:443".into();
    let sections = &mut site.pages[0].sections;
    sections.push(sections[0].clone());
    let out = render(&site);
    let html = fs::read_to_string(out.path().join("index.html")).unwrap();
    assert_eq!(html.matches("/assets/plinth-frames.mjs").count(), 1);
    assert!(out.path().join("assets/plinth-frames.mjs").is_file());
    assert_eq!(html.matches("<figure>").count(), 4);
    assert!(html.contains("href=\"/translate.svg\"><img"));
    assert!(html.contains("loading=\"lazy\""));
    assert!(!html.contains("Drawing archive"));
    assert!(html.contains("aria-current=\"page\">Folio"));
    let other = fs::read_to_string(out.path().join("drawings/index.html")).unwrap();
    assert!(!other.contains("plinth-frames"));
    assert!(other.contains("aria-current=\"page\">Drawings"));
}

#[test]
fn family_and_frame_text_are_escaped_even_without_enhancement() {
    let mut site = project();
    site.family.as_mut().unwrap().name = "Field & <Circle>".into();
    #[allow(irrefutable_let_patterns)]
    if let ProjectSection::Hero(hero) = &mut site.pages[0].sections[0] {
        hero.frames[0].caption = "<strong>First</strong>".into();
        hero.frames[0].alt = "A \"curve\"".into();
        hero.frames[1].action = None;
    }
    let out = render(&site);
    let html = fs::read_to_string(out.path().join("index.html")).unwrap();
    assert!(html.contains("by Field &amp; &lt;Circle&gt;"));
    assert!(html.contains("&lt;strong&gt;First&lt;/strong&gt;"));
    assert!(html.contains("alt=\"A &quot;curve&quot;\""));
    assert!(!html.contains("Open translation drawing"));
}

#[test]
fn invalid_assets_links_and_overlapping_output_paths_fail_validation() {
    let mut site = project();
    let family = site.family.as_mut().unwrap();
    family.mark_src = Some("/missing.svg".into());
    family.links[0].href = "/drawings".into();
    family.links[1].href = "http://other.example/".into();
    rejects(&site, "family.mark_src", "missing.svg");
    rejects(&site, "family.links", "links[1]");
    rejects(&site, "family.links", "links[2]");
    let mut collision = project();
    collision.assets.push(Asset::new(
        "tests/frames/rotate.svg",
        "/assets/plinth-frames.mjs",
    ));
    rejects(&collision, "project.output.collision", "plinth-frames.mjs");
}

#[test]
fn slashless_absolute_actions_and_equivalent_local_routes_are_duplicates() {
    let mut site = project();
    let family = site.family.as_mut().unwrap();
    family.links[0].href = "/?tab=grid".into();
    family.links[1].href = "https://FOLIO.example.org?tab=grid".into();
    #[allow(irrefutable_let_patterns)]
    if let ProjectSection::Hero(hero) = &mut site.pages[0].sections[0] {
        hero.frames[0].action.as_mut().unwrap().href = "/#detail".into();
        hero.frames[1].action.as_mut().unwrap().href = "https://Folio.example.org#detail".into();
    }
    rejects(&site, "family.links", "links[1]");
    rejects(&site, "hero.frames", "frames[1].action");
}

#[test]
fn invalid_figures_name_the_offending_frame() {
    let mut site = project();
    #[allow(irrefutable_let_patterns)]
    if let ProjectSection::Hero(hero) = &mut site.pages[0].sections[0] {
        hero.frames[0].alt.clear();
        hero.frames[1].label = " Rotate ".into();
        hero.frames[1].caption = " ".into();
        hero.frames[1].src = "/%2e%2e/rotate.svg".into();
        hero.frames[1].action.as_mut().unwrap().href = "//example.org".into();
    }
    for field in [
        "[0].alt",
        "[1].label",
        "[1].caption",
        "[1].src",
        "[1].action",
    ] {
        rejects(&site, "hero.frames", field);
    }
    let mut mixed = project();
    #[allow(irrefutable_let_patterns)]
    if let ProjectSection::Hero(hero) = &mut mixed.pages[0].sections[0] {
        hero.frames.pop();
        hero.preview_still = Some("/rotate.svg".into());
    }
    rejects(&mixed, "hero.frames", "two figures");
    rejects(&mixed, "hero.frames", "preview");
}

#[cfg(feature = "brick-company")]
#[test]
fn parent_site_does_not_repeat_its_brand_or_ship_ambient_motion() {
    let mut site = load_project_site("tests/frames/company.toml").unwrap();
    site.family.as_mut().unwrap().href = "https://Meridian.example.org".into();
    let out = render(&site);
    let html = fs::read_to_string(out.path().join("index.html")).unwrap();
    assert!(html.contains("pp-family-nav"));
    for marker in [
        "pp-family-link",
        "aria-current=",
        "company-motion-toggle",
        "<canvas",
        "pp-editorial-art",
        "orbital.mjs",
    ] {
        assert!(!html.contains(marker), "{marker}");
    }
    assert!(!out.path().join("orbital.mjs").exists());
    let index = fs::read_to_string(out.path().join("index-of-works/index.html")).unwrap();
    assert!(index.contains("aria-current=\"page\">Index"));
}

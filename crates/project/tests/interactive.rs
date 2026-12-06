#![cfg(all(feature = "brick-widget", feature = "brick-nexus-highlights"))]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use plinth_project::bricks::{nexus_highlights::NexusTrack, widget::WidgetMountMode};
use plinth_project::{
    Asset, ProjectSection, ProjectSite, RenderError, RenderOptions, load_project_site,
    project_watch_paths, render_static, validate_output_directory, validate_site,
};
use serde_json::{Value, json};

const PAGE: &str = r#"
[site]
title = "Interactive"
description = "Public fixtures"
[[pages]]
slug = "index"
title = "Home"
"#;
const WIDGET: &str = r#"
[[pages.sections]]
type = "widget"
id = "example"
bundle_dir = "widgets/example"
fallback_html = "<p>Static widget fallback</p>"
"#;
const NEXUS: &str = r#"
[[pages.sections]]
type = "nexus_highlights"
endpoint = "https://nexus.example/api/public/v1/highlights"
"#;

struct Fixture {
    dir: tempfile::TempDir,
    bundle: PathBuf,
    config: PathBuf,
    out: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("source/widgets/example");
        fs::create_dir_all(&bundle).unwrap();
        fs::write(bundle.join("index.js"), "export function mount() {}").unwrap();
        fs::write(bundle.join("example_bg.wasm"), b"\0asm").unwrap();
        let config = dir.path().join("source/plinth-project.toml");
        let out = dir.path().join("public");
        Self {
            dir,
            bundle,
            config,
            out,
        }
    }

    fn site(&self, sections: &str) -> ProjectSite {
        fs::write(&self.config, format!("{PAGE}{sections}")).unwrap();
        load_project_site(&self.config).unwrap()
    }

    fn render(&self, site: &ProjectSite) -> String {
        render_static(site, &RenderOptions::new(&self.out)).unwrap();
        fs::read_to_string(self.out.join("index.html")).unwrap()
    }

    fn check_error(&self, sections: &str, expected: &str) {
        let site = self.site(sections);
        let report = validate_site(&site);
        assert!(report.has_errors(), "{sections}");
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.message.contains(expected)),
            "{report:?}"
        );
    }
}

#[test]
fn empty_slug_renders_at_root_and_unsafe_slugs_do_not_clean_output() {
    let fixture = Fixture::new();
    let mut site = fixture.site("");
    site.pages[0].slug.clear();
    assert!(fixture.render(&site).contains("Home"));
    assert!(
        fs::read_to_string(fixture.out.join("sitemap.xml"))
            .unwrap()
            .contains("<loc>/</loc>")
    );
    let manifest_out = fixture.dir.path().join("published");
    fs::write(
        &fixture.config,
        PAGE.replace("slug = \"index\"", "slug = \"\""),
    )
    .unwrap();
    let publish = Command::new(env!("CARGO_BIN_EXE_plinth-project"))
        .args(["publish", "--config"])
        .arg(&fixture.config)
        .arg("--out")
        .arg(&manifest_out)
        .output()
        .unwrap();
    assert!(
        publish.status.success(),
        "{}",
        String::from_utf8_lossy(&publish.stderr)
    );
    let manifest: Value = serde_json::from_slice(
        &fs::read(manifest_out.join("plinth-project-manifest.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["pages"][0]["path"], json!("index.html"));
    let sentinel = fixture.out.join("sentinel");
    fs::write(&sentinel, "keep").unwrap();
    for slug in [
        "../escape",
        "/etc",
        r"\etc",
        r"guides\intro",
        r"nested\..\escape",
        "C:escape",
        "bad\nslug",
    ] {
        site.pages[0].slug = slug.into();
        let Err(RenderError::Diagnostics(report)) =
            render_static(&site, &RenderOptions::new(&fixture.out))
        else {
            panic!("expected a diagnostic for {slug:?}");
        };
        assert_eq!(report.diagnostics[0].code, "project.page.slug");
        assert!(sentinel.is_file());
    }
}

#[test]
fn validates_normalized_asset_output_targets() {
    let fixture = Fixture::new();
    for (target, code) in [
        (
            "./assets/plinth-widget-loader.mjs",
            "project.output.collision",
        ),
        ("assets//widgets/example/x.js", "project.output.collision"),
        (
            r"/assets\plinth-nexus-highlights.mjs",
            "project.asset.target",
        ),
        (r"assets\logo.svg", "project.asset.target"),
        ("/assets/../escape", "project.asset.target"),
        ("/C:escape", "project.asset.target"),
        ("/./", "project.asset.target"),
    ] {
        let site = fixture
            .site(&format!("{WIDGET}{NEXUS}"))
            .asset(Asset::new(fixture.bundle.join("index.js"), target));
        let report = validate_site(&site);
        assert!(
            report.diagnostics.iter().any(|d| d.code == code),
            "{target}: {report:?}"
        );
    }
}

#[test]
fn empty_bundle_dir_reaches_widget_validation() {
    let fixture = Fixture::new();
    let site = fixture.site(&WIDGET.replace("widgets/example", ""));
    validate_output_directory(&site, &fixture.out).unwrap();
    let Err(RenderError::Diagnostics(report)) =
        render_static(&site, &RenderOptions::new(&fixture.out))
    else {
        panic!("expected a diagnostic for an empty widget bundle directory");
    };
    assert_eq!(report.diagnostics[0].code, "widget.bundle");
}

#[test]
fn parses_default_and_full_interactive_section_configs() {
    let fixture = Fixture::new();
    let site = fixture.site(&format!("{WIDGET}{NEXUS}"));
    let [
        ProjectSection::Widget(widget),
        ProjectSection::NexusHighlights(nexus),
    ] = site.pages[0].sections.as_slice()
    else {
        panic!("missing interactive sections")
    };
    assert_eq!(widget.bundle_dir, fixture.bundle);
    assert_eq!(widget.entry, "index.js");
    assert_eq!(widget.mount_mode, WidgetMountMode::Click);
    assert_eq!(widget.wasm, None);
    assert!(widget.requires.is_empty());
    assert!(widget.props.is_empty());
    assert_eq!(nexus.id, "nexus-highlights");
    assert_eq!(nexus.track, NexusTrack::All);
    assert_eq!(nexus.max_items, 6);
    assert!(nexus.ws_endpoint.is_none());
    assert!(nexus.snapshot_url.is_none());
    assert!(site.source_paths.contains(&fixture.bundle));
    assert!(
        project_watch_paths(&fixture.config)
            .unwrap()
            .contains(&fixture.bundle)
    );

    let site = fixture.site(&format!(
        r#"{WIDGET}
entry = "index.js"
wasm = "example_bg.wasm"
eyebrow = "Demo"
heading = "Widget"
intro = "Try it"
caption = "Widget caption"
mount_mode = "visible"
requires = ["webgl2", "webgpu"]
aspect_ratio = "16 / 9"
min_height = "20rem"
poster_src = "/assets/desktop.svg"
poster_mobile_src = "assets/mobile.svg"
poster_alt = "A preview"
cta_label = "Launch demo"
max_wasm_kb = 1
[pages.sections.props]
theme = {{ contrast = true, sizes = [12, 16], since = 2026-01-01 }}
{NEXUS}
id = "public"
eyebrow = "Nexus"
heading = "Latest reviews"
intro = "Read the findings"
ws_endpoint = "wss://nexus.example/api/public/v1/highlights/ws?format=bin"
snapshot_url = "/assets/snapshot.json"
track = "phemus"
max_items = 5
fallback_href = "https://nexus.example/"
fallback_label = "Browse Nexus"
pending_note = "No reviews have been published yet."
"#
    ));
    let [
        ProjectSection::Widget(widget),
        ProjectSection::NexusHighlights(nexus),
    ] = site.pages[0].sections.as_slice()
    else {
        panic!("missing interactive sections")
    };
    assert_eq!(widget.mount_mode, WidgetMountMode::Visible);
    assert_eq!(
        widget.props["theme"],
        json!({"contrast": true, "sizes": [12, 16], "since": "2026-01-01"})
    );
    assert_eq!(nexus.track, NexusTrack::Phemus);
    assert_eq!(nexus.max_items, 5);
    let html = fixture.render(&site);
    for fragment in [
        "data-widget-mount-mode=\"visible\"",
        "data-widget-requires=\"webgl2,webgpu\"",
        "style=\"aspect-ratio:16 / 9;min-height:20rem;\"",
        "<source media=\"(max-width: 640px)\" srcset=\"assets/mobile.svg\">",
        "src=\"/assets/desktop.svg\" alt=\"A preview\"",
        "<button type=\"button\" class=\"pp-widget-launch\" disabled>Launch demo</button>",
        "<noscript><p class=\"pp-widget-status\">JavaScript is required to launch the interactive view.</p></noscript>",
        "Widget caption",
        "data-track=\"phemus\"",
        "data-max-items=\"5\"",
        "data-snapshot-url=\"/assets/snapshot.json\"",
        "Browse Nexus",
        "No reviews have been published yet.",
    ] {
        assert!(html.contains(fragment), "{fragment}");
    }
    for section in [WIDGET, NEXUS] {
        fs::write(
            &fixture.config,
            format!("{PAGE}{section}\nunknown_field = true\n"),
        )
        .unwrap();
        assert!(
            load_project_site(&fixture.config)
                .err()
                .unwrap()
                .to_string()
                .contains("unknown field")
        );
    }
}

#[test]
fn rejects_bad_widget_config_and_protects_bundle_from_output_cleanup() {
    let fixture = Fixture::new();
    for (config, message) in [
        (
            WIDGET.replace("widgets/example", "widgets/missing"),
            "bundle_dir",
        ),
        (WIDGET.replace("widgets/example", ""), "bundle_dir is empty"),
        (
            format!("{WIDGET}\nentry = 'missing.js'"),
            "entry is not a file",
        ),
        (
            format!("{WIDGET}\nwasm = 'missing.wasm'"),
            "wasm is not a file",
        ),
        (format!("{WIDGET}\nentry = '../index.js'"), "unsafe entry"),
        (
            format!("{WIDGET}\nwasm = '/example_bg.wasm'"),
            "unsafe wasm",
        ),
        (
            format!("{WIDGET}\nwasm = 'nested\\path.wasm'"),
            "unsafe wasm",
        ),
        (format!("{WIDGET}\nmax_wasm_kb = 0"), "exceeds max_wasm_kb"),
        (
            format!("{WIDGET}\nposter_src = '/assets/poster.svg'"),
            "poster_alt",
        ),
        (
            WIDGET.replace("<p>Static widget fallback</p>", " "),
            "non-empty fallback_html",
        ),
        (
            format!("{WIDGET}\nposter_mobile_src = '/assets/%2e%2e/private.svg'"),
            "safe image",
        ),
        (
            format!("{WIDGET}\nposter_src = 'javascript:alert(1)'\nposter_alt = 'Image'"),
            "safe image",
        ),
        (
            format!("{WIDGET}\naspect_ratio = '16/9; color: red'"),
            "invalid aspect_ratio",
        ),
        (
            format!("{WIDGET}\nmin_height = '1px{{}}'"),
            "invalid min_height",
        ),
        (
            WIDGET.replace("id = \"example\"", "id = \"main-content\""),
            "Invalid or duplicate page ID",
        ),
        (
            WIDGET.replace("id = \"example\"", "id = \"\""),
            "Invalid or duplicate page ID",
        ),
        (format!("{WIDGET}{WIDGET}"), "Invalid or duplicate page ID"),
    ] {
        fixture.check_error(&config, message);
    }
    let site = fixture.site(WIDGET);
    for output in [&fixture.bundle, &fixture.bundle.join("generated")] {
        assert!(validate_output_directory(&site, output).is_err());
        assert!(render_static(&site, &RenderOptions::new(output)).is_err());
    }
    assert!(fixture.bundle.join("index.js").is_file());
    fs::create_dir_all(fixture.bundle.join("nested")).unwrap();
    fs::write(fixture.bundle.join("nested/oversize.wasm"), vec![0; 1024]).unwrap();
    fixture.check_error(&format!("{WIDGET}\nmax_wasm_kb = 1"), "exceeds max_wasm_kb");
    assert!(
        !validate_site(&fixture.site(&format!(
            "{WIDGET}\nwasm = 'example_bg.wasm'\nmax_wasm_kb = 1"
        )))
        .has_errors()
    );

    fs::create_dir(&fixture.out).unwrap();
    fs::write(fixture.out.join("sentinel"), "keep").unwrap();
    let invalid = fixture.site(&format!("{WIDGET}\nentry = '../outside.js'"));
    assert!(render_static(&invalid, &RenderOptions::new(&fixture.out)).is_err());
    assert!(fixture.out.join("sentinel").is_file());
}

#[cfg(unix)]
#[test]
fn honors_internal_symlinks_but_rejects_escaping_broken_cyclic_and_special_entries() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    let alias = fixture.bundle.join("alias.js");
    symlink("index.js", &alias).unwrap();
    let html = fixture.render(&fixture.site(&format!("{WIDGET}\nentry = 'alias.js'")));
    let base = asset_base(&html).trim_start_matches('/');
    assert_eq!(
        fs::read(fixture.out.join(base).join("alias.js")).unwrap(),
        b"export function mount() {}"
    );
    fs::remove_file(alias).unwrap();

    let outside = fixture.dir.path().join("outside");
    fs::write(&outside, "not public").unwrap();
    for (target, name, message) in [
        (outside.as_path(), "escape", "escapes bundle_dir"),
        (
            std::path::Path::new("../../../outside"),
            "relative-escape",
            "escapes bundle_dir",
        ),
        (
            std::path::Path::new("missing"),
            "broken",
            "broken or cyclic symlink",
        ),
        (
            std::path::Path::new("loop"),
            "loop",
            "broken or cyclic symlink",
        ),
        (std::path::Path::new("."), "recursive", "cyclic directory"),
    ] {
        let link = fixture.bundle.join(name);
        symlink(target, &link).unwrap();
        fixture.check_error(WIDGET, message);
        fs::remove_file(link).unwrap();
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::{fd::AsRawFd as _, unix::net::UnixListener};
        // A long TMPDIR can exceed the socket pathname limit.
        let fd = fs::File::open(&fixture.bundle).unwrap();
        let _listener =
            UnixListener::bind(format!("/proc/self/fd/{}/socket", fd.as_raw_fd())).unwrap();
        fixture.check_error(WIDGET, "not a regular file or directory");
    }
}

fn asset_base(html: &str) -> &str {
    html.split_once("data-widget-asset-base=\"")
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0
}

#[test]
fn hashes_and_copies_every_widget_file_and_escapes_props_without_changing_values() {
    let fixture = Fixture::new();
    let nested = fixture.bundle.join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("data.json"), "[1]").unwrap();
    fs::write(fixture.bundle.join("secondary.wasm"), "secondary").unwrap();
    let site = fixture.site(&format!(
        "{WIDGET}\n[pages.sections.props]\n\
        label = '</script><!--\u{2028}\u{2029}'"
    ));
    let first = fixture.render(&site);
    let base = asset_base(&first);
    let hash = base.trim_end_matches('/').rsplit('/').next().unwrap();
    assert_eq!(hash.len(), 16);
    assert!(
        hash.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    assert!(base.starts_with("/assets/widgets/example/"));
    for (file, expected) in [
        ("index.js", b"export function mount() {}".as_slice()),
        ("example_bg.wasm", b"\0asm"),
        ("secondary.wasm", b"secondary"),
        ("nested/data.json", b"[1]"),
    ] {
        assert_eq!(
            fs::read(fixture.out.join(base.trim_start_matches('/')).join(file)).unwrap(),
            expected
        );
    }
    assert!(first.contains(&format!("data-widget-entry=\"{base}index.js\"")));
    assert!(first.contains(&format!("data-widget-wasm=\"{base}example_bg.wasm\"")));
    let props = first
        .split_once("class=\"pp-widget-props\">")
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert!(
        props.contains(r"<\/script><\u0021--\u2028\u2029"),
        "{props}"
    );
    assert_eq!(
        serde_json::from_str::<Value>(props).unwrap(),
        json!({"label": "</script><!--\u{2028}\u{2029}"})
    );
    assert_eq!(asset_base(&fixture.render(&site)), base);
    fs::write(nested.join("data.json"), "[2]").unwrap();
    assert_ne!(asset_base(&fixture.render(&site)), base);
    assert!(!fixture.out.join(base.trim_start_matches('/')).exists());

    fs::remove_file(fixture.bundle.join("example_bg.wasm")).unwrap();
    let html = fixture.render(&site);
    assert!(html.contains(&format!(
        "data-widget-wasm=\"{}secondary.wasm\"",
        asset_base(&html)
    )));
    fs::write(fixture.bundle.join("another.wasm"), "ambiguous").unwrap();
    assert!(fixture.render(&site).contains("data-widget-wasm=\"\""));
}

#[test]
fn validates_nexus_urls_counts_and_page_ids() {
    let fixture = Fixture::new();
    for (config, message) in [
        (
            NEXUS.replace(
                "https://nexus.example/api/public/v1/highlights",
                "//nexus.example/highlights",
            ),
            "endpoint must",
        ),
        (
            NEXUS.replace(
                "\"https://nexus.example/api/public/v1/highlights\"",
                r"'/\nexus.example'",
            ),
            "endpoint must",
        ),
        (
            NEXUS.replace("https://nexus.example/api/public/v1/highlights", "https://"),
            "endpoint must",
        ),
        (
            format!("{NEXUS}\nws_endpoint = 'https://nexus.example/ws'"),
            "ws_endpoint",
        ),
        (
            format!("{NEXUS}\nws_endpoint = '//nexus.example/ws'"),
            "ws_endpoint",
        ),
        (
            format!("{NEXUS}\nws_endpoint = '/highlights/../ws'"),
            "ws_endpoint",
        ),
        (
            format!("{NEXUS}\nws_endpoint = '/highlights/.%2e/ws'"),
            "ws_endpoint",
        ),
        (
            format!("{NEXUS}\nsnapshot_url = 'javascript:bad'"),
            "snapshot_url",
        ),
        (
            format!("{NEXUS}\nfallback_href = 'data:text/html,unsafe'"),
            "fallback_href",
        ),
        (format!("{NEXUS}\nmax_items = 0"), "max_items"),
        (format!("{NEXUS}\nmax_items = 51"), "max_items"),
        (
            format!("{NEXUS}\nid = 'company-navigation'"),
            "Invalid or duplicate page ID",
        ),
        (format!("{NEXUS}{NEXUS}"), "Invalid or duplicate page ID"),
        (
            format!("{WIDGET}{NEXUS}\nid = 'example'"),
            "Invalid or duplicate page ID",
        ),
    ] {
        fixture.check_error(&config, message);
    }
}

#[test]
fn nexus_accepts_a_root_relative_websocket_path() {
    let fixture = Fixture::new();
    let site = fixture.site(&format!(
        "{NEXUS}\nws_endpoint = '/highlights/ws?format=json'"
    ));
    assert!(
        fixture
            .render(&site)
            .contains(r#"data-ws-endpoint="/highlights/ws?format=json""#)
    );
}

#[cfg(feature = "brick-content")]
#[test]
fn preserves_legacy_project_ids_and_checks_interactive_anchor_collisions() {
    let fixture = Fixture::new();
    let content = r#"
[[pages.sections]]
type = "content"
id = "section.one"
html = "<p>Existing anchor</p>"
"#;
    assert!(
        fixture
            .render(&fixture.site(content))
            .contains(r#"id="section.one""#)
    );
    let content = content.replace("section.one", "example");
    for sections in [format!("{content}{WIDGET}"), format!("{WIDGET}{content}")] {
        fixture.check_error(&sections, "Invalid or duplicate page ID on index: example");
    }
    fixture.check_error(
        &format!("{NEXUS}\nid = 'section.one'"),
        "Invalid or duplicate page ID on index: section.one",
    );
}

#[test]
fn gates_assets_and_scripts_by_site_and_page_and_inspects_section_types() {
    let fixture = Fixture::new();
    let widget_module = "assets/plinth-widget-loader.mjs";
    let nexus_module = "assets/plinth-nexus-highlights.mjs";
    let site = fixture.site("");
    let html = fixture.render(&site);
    for path in [widget_module, nexus_module] {
        assert!(!fixture.out.join(path).exists());
        assert!(!html.contains(path));
    }
    let site = fixture.site(&format!(
        r#"{WIDGET}
[[pages]]
slug = "public"
title = "Highlights"
{NEXUS}
[[pages]]
slug = "about"
title = "About"
"#
    ));
    let widget = fixture.render(&site);
    let nexus = fs::read_to_string(fixture.out.join("public/index.html")).unwrap();
    let about = fs::read_to_string(fixture.out.join("about/index.html")).unwrap();
    for (module, present, absent) in [
        (widget_module, widget, &nexus),
        (nexus_module, nexus.clone(), &about),
    ] {
        assert!(fixture.out.join(module).is_file());
        assert_eq!(
            present
                .matches(&format!("<script type=\"module\" src=\"/{module}\">"))
                .count(),
            1
        );
        assert!(!absent.contains(module));
        assert!(!about.contains(module));
        if module == widget_module {
            assert!(!present.contains(nexus_module));
        }
    }
    assert!(nexus.contains("Live public highlights appear here once published to Nexus."));
    assert!(!nexus.contains("pp-nexus-metric"));
    assert!(!nexus.contains("pp-nexus-card"));
    let inspect = Command::new(env!("CARGO_BIN_EXE_plinth-project"))
        .args(["inspect", "--json", "--config"])
        .arg(&fixture.config)
        .output()
        .unwrap();
    assert!(
        inspect.status.success(),
        "{}",
        String::from_utf8_lossy(&inspect.stderr)
    );
    let inspect: Value = serde_json::from_slice(&inspect.stdout).unwrap();
    assert_eq!(inspect["pages"][0]["sections"], json!(["widget"]));
    assert_eq!(inspect["pages"][1]["sections"], json!(["nexus_highlights"]));
}

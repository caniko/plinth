mod bundle;
mod render;

use std::path::PathBuf;

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

pub(crate) use bundle::Bundle;
pub(crate) use render::render;

pub(crate) const MODULE: (&str, &str) = (
    "assets/plinth-widget-loader.mjs",
    include_str!("loader.mjs"),
);

pub struct WidgetBrick;

impl super::ProjectBrick for WidgetBrick {
    fn name(&self) -> &'static str {
        "widget"
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Widget {
    pub id: String,
    pub eyebrow: Option<String>,
    pub heading: Option<String>,
    pub intro: Option<String>,
    pub caption: Option<String>,
    pub bundle_dir: PathBuf,
    #[serde(default = "default_entry")]
    pub entry: String,
    pub wasm: Option<String>,
    #[serde(default)]
    pub mount_mode: WidgetMountMode,
    #[serde(default)]
    pub requires: Vec<WidgetCapability>,
    pub aspect_ratio: Option<String>,
    pub min_height: Option<String>,
    pub poster_src: Option<String>,
    pub poster_mobile_src: Option<String>,
    pub poster_alt: Option<String>,
    pub cta_label: Option<String>,
    pub max_wasm_kb: Option<u64>,
    pub fallback_html: Option<String>,
    #[serde(default, deserialize_with = "props_from_toml")]
    pub props: Map<String, Value>,
}

impl Widget {
    pub(crate) fn output_path(&self) -> String {
        format!("assets/widgets/{}", self.id)
    }

    pub(crate) fn validate_presentation(&self) -> impl Iterator<Item = &'static str> {
        let has_poster = self.poster_src.is_some();
        let nonblank = |value: Option<&str>| value.is_some_and(|text| !text.trim().is_empty());
        [
            (
                has_poster && !nonblank(self.poster_alt.as_deref()),
                "poster_alt must not be empty when poster_src is set",
            ),
            (
                !has_poster && !nonblank(self.fallback_html.as_deref()),
                "provide poster_src or non-empty fallback_html",
            ),
            (
                self.poster_src
                    .iter()
                    .chain(&self.poster_mobile_src)
                    .any(|src| !super::interactive::safe_poster(src)),
                "poster_src and poster_mobile_src must be safe image URLs or paths",
            ),
            (
                self.aspect_ratio
                    .as_deref()
                    .is_some_and(|value| !aspect_ratio(value)),
                "invalid aspect_ratio",
            ),
            (
                self.min_height
                    .as_deref()
                    .is_some_and(|value| !min_height(value)),
                "invalid min_height",
            ),
        ]
        .into_iter()
        .filter_map(|(invalid, message)| invalid.then_some(message))
    }
}

fn default_entry() -> String {
    "index.js".into()
}

fn props_from_toml<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Map<String, Value>, D::Error> {
    Ok(json_object(toml::Table::deserialize(deserializer)?))
}

fn json_object(table: toml::Table) -> Map<String, Value> {
    table
        .into_iter()
        .map(|(key, value)| (key, json_value(value)))
        .collect()
}

fn json_value(value: toml::Value) -> Value {
    match value {
        toml::Value::String(v) => Value::from(v),
        toml::Value::Integer(v) => Value::from(v),
        toml::Value::Float(v) => Value::from(v),
        toml::Value::Boolean(v) => Value::from(v),
        toml::Value::Datetime(v) => Value::from(v.to_string()),
        toml::Value::Array(v) => Value::Array(v.into_iter().map(json_value).collect()),
        toml::Value::Table(v) => Value::Object(json_object(v)),
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetMountMode {
    #[default]
    Click,
    Visible,
    Eager,
}

impl WidgetMountMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Visible => "visible",
            Self::Eager => "eager",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetCapability {
    Webgl2,
    Webgpu,
}

impl WidgetCapability {
    fn as_str(self) -> &'static str {
        match self {
            Self::Webgl2 => "webgl2",
            Self::Webgpu => "webgpu",
        }
    }
}

fn number(value: &str) -> Option<f64> {
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'.')
    {
        return None;
    }
    value.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn aspect_ratio(value: &str) -> bool {
    let value = value.trim();
    if value == "auto" {
        return true;
    }
    let parts = value.strip_prefix("auto ").unwrap_or(value);
    let positive = |part: &str| number(part.trim()).is_some_and(|n| n > 0.0);
    parts
        .split_once('/')
        .map_or_else(|| positive(parts), |(a, b)| positive(a) && positive(b))
}

fn min_height(value: &str) -> bool {
    let value = value.trim();
    if matches!(
        value,
        "auto" | "min-content" | "max-content" | "fit-content" | "stretch"
    ) {
        return true;
    }
    let suffix = value.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    let digits = &value[..value.len() - suffix.len()];
    number(digits).is_some_and(|n| {
        (n == 0.0 && suffix.is_empty())
            || matches!(
                suffix,
                "px" | "em"
                    | "rem"
                    | "ch"
                    | "ex"
                    | "%"
                    | "vh"
                    | "vw"
                    | "vmin"
                    | "vmax"
                    | "svh"
                    | "lvh"
                    | "dvh"
                    | "svw"
                    | "lvw"
                    | "dvw"
                    | "cm"
                    | "mm"
                    | "in"
                    | "pt"
                    | "pc"
                    | "q"
            )
    })
}

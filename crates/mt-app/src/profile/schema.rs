use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub type Fields = serde_json::Map<String, Value>;

// Validate known structure while retaining extension fields and exact JSON numbers.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileData {
    pub app: Fields,
    pub units: Units,
    pub widget_templates: BTreeMap<String, Template>,
    pub layouts: Vec<Layout>,
    pub active_layout_id: Option<String>,
    #[serde(default)]
    pub bindings: BTreeMap<String, Vec<mt_model::app::hotkeys::Binding>>,
    #[serde(default)]
    pub input_devices: Vec<Fields>,
    #[serde(default)]
    pub auto_switch_rules: Vec<Fields>,
}
#[derive(Clone, Deserialize)]
pub struct Units {
    pub system: System,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    #[default]
    Metric,
    Imperial,
}
#[derive(Clone, Deserialize)]
pub struct Template {
    pub enabled: bool,
    pub size: Size,
    pub design: Option<Size>,
    pub settings: Fields,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Size {
    pub width: f64,
    pub height: f64,
    #[serde(flatten)]
    pub extra: Fields,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    #[serde(flatten)]
    pub extra: Fields,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub id: String,
    pub name: String,
    pub created_at: serde_json::Number,
    pub monitors: Vec<Monitor>,
    #[serde(flatten)]
    pub extra: Fields,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_page_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_page_id: Option<String>,
    pub name: String,
    pub bounds: Rect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<Vec<Page>>,
    pub widgets: Vec<Widget>,
    #[serde(flatten)]
    pub extra: Fields,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold_to_show: Option<bool>,
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub extra: Fields,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Widget {
    pub id: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotkeys: Option<bool>,
    pub frame: Rect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<Size>,
    pub settings: Fields,
    #[serde(flatten)]
    pub extra: Fields,
}

#[derive(Clone, Debug)]
pub struct Settings(std::sync::Arc<Value>);
impl Settings {
    pub fn checked(value: Value) -> io::Result<Self> {
        ProfileData::deserialize(&value)?;
        Ok(Self(value.into()))
    }
    pub fn value(&self) -> &Value {
        &self.0
    }
    pub(super) fn initial() -> Self {
        Self(
            json!({"app":{},"units":{"system":"metric"},"widgetTemplates":{},"layouts":[],"activeLayoutId":null}).into(),
        )
    }
}

use super::*;
use serde::Deserialize;
use std::collections::BTreeMap;
pub type Fields = serde_json::Map<String, Value>;

// Validate known structure while retaining extension fields and exact JSON numbers.
#[derive(Deserialize)]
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
#[derive(Deserialize)]
pub struct Units {
    pub system: System,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    Metric,
    Imperial,
}
#[derive(Deserialize)]
pub struct Template {
    pub enabled: bool,
    pub size: Size,
    pub design: Option<Size>,
    pub settings: Fields,
}
#[derive(Deserialize)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}
#[derive(Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub z: Option<f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub id: String,
    pub name: String,
    pub created_at: f64,
    pub monitors: Vec<Monitor>,
}
#[derive(Deserialize)]
pub struct Monitor {
    pub name: String,
    pub bounds: Rect,
    pub pages: Option<Vec<Page>>,
    pub widgets: Vec<Widget>,
}
#[derive(Deserialize)]
pub struct Page {
    pub id: String,
    pub name: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Widget {
    pub id: String,
    pub r#type: String,
    pub page_id: Option<String>,
    pub enabled: bool,
    pub hotkeys: Option<bool>,
    pub frame: Rect,
    pub design: Option<Size>,
    pub settings: Fields,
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

use super::*;
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

const MAX_JS_INTEGER: f64 = 9_007_199_254_740_991.;

type KnownWidgets = BTreeMap<String, BTreeMap<String, Field>>;

// The e255d6588 Tauri format. The descriptors under each id come from
// WIDGETS[*].settingsSchema.shape after dropping labels, defaults and steps.
// Common appearance fields apply unless a widget declares its own constraint.
static WIDGETS: LazyLock<std::result::Result<KnownWidgets, serde_json::Error>> =
    LazyLock::new(|| serde_json::from_str(include_str!("tauri_fields.json")));

#[derive(Deserialize)]
struct Field {
    #[serde(default)]
    nullable: bool,
    #[serde(flatten)]
    kind: Kind,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Kind {
    Bool,
    Number { min: Option<f64>, max: Option<f64> },
    Choice { options: Vec<Value> },
    Color,
    NumRecord,
    FileName,
    Order,
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|value| value.abs() <= MAX_JS_INTEGER)
}

fn color(value: &Value) -> bool {
    let Some(value) = value.as_str().filter(|value| value.len() <= MAX_TEXT) else {
        return false;
    };
    if let Some(hex) = value.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8)
            && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    value == "transparent"
        || value.split_once('(').is_some_and(|(function, parameters)| {
            matches!(
                function.to_ascii_lowercase().as_str(),
                "rgb" | "rgba" | "hsl" | "hsla"
            ) && parameters
                .strip_suffix(')')
                .is_some_and(|parameters| !parameters.contains(')'))
        })
}

fn file_name(value: &Value) -> bool {
    let Some(value) = value.as_str().filter(|value| value.len() <= 128) else {
        return false;
    };
    value
        .as_bytes()
        .first()
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        && !value.contains("..")
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

impl Kind {
    fn accepts(&self, value: &Value) -> bool {
        match self {
            Self::Bool => value.is_boolean(),
            Self::Number { min, max } => number(value).is_some_and(|number| {
                min.is_none_or(|min| number >= min) && max.is_none_or(|max| number <= max)
            }),
            Self::Choice { options } => options.iter().any(|option| {
                option == value
                    || option
                        .as_f64()
                        .zip(value.as_f64())
                        .is_some_and(|(left, right)| left == right)
            }),
            Self::Color => color(value),
            Self::NumRecord => value.as_object().is_some_and(|values| {
                values.len() <= MAX_WIDGETS
                    && values.iter().all(|(key, value)| {
                        identifier(key)
                            && !matches!(key.as_str(), "__proto__" | "constructor" | "prototype")
                            && number(value).is_some()
                    })
            }),
            Self::FileName => file_name(value),
            Self::Order => value.as_array().is_some_and(|values| {
                values.len() <= MAX_WIDGETS
                    && values
                        .iter()
                        .all(|value| value.as_str().is_some_and(identifier))
            }),
        }
    }
}

pub(super) fn validate(widget: &Widget) -> std::result::Result<(), LayoutFileError> {
    let catalogue = WIDGETS
        .as_ref()
        .map_err(|_| LayoutFileError::Invalid("Invalid bundled layout schema"))?;
    let Some(wire) = catalogue.get(&widget.r#type) else {
        return Err(LayoutFileError::Invalid("Unsupported widget type"));
    };
    for (key, value) in &widget.settings {
        let valid = if let Some(field) = wire.get(key) {
            (field.nullable && value.is_null()) || field.kind.accepts(value)
        } else {
            match key.as_str() {
                "opacity" => number(value).is_some_and(|value| (0. ..=1.).contains(&value)),
                "fontScale" => number(value).is_some_and(|value| value > 0.),
                "backgroundColor" | "borderColor" => color(value),
                _ => false,
            }
        };
        if !valid {
            return Err(LayoutFileError::InvalidSetting {
                kind: widget.r#type.clone(),
                key: key.clone(),
            });
        }
    }
    Ok(())
}

pub(super) fn strip_local_assets(widget: &mut Widget) {
    if let Some(wire) = WIDGETS
        .as_ref()
        .ok()
        .and_then(|catalogue| catalogue.get(&widget.r#type))
    {
        widget.settings.retain(|key, _| {
            wire.get(key)
                .is_none_or(|field| !matches!(field.kind, Kind::FileName))
        });
    }
}

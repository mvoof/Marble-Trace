use mt_app::{
    profile::schema::Fields,
    screens::{ResolveSettings, ScreenId, Screens},
};
use mt_design::Catalog;
use mt_presentation::{Appearance, Content, Frame, Item};
use mt_telemetry::native::{Demand, View};
use serde::Deserialize;
use std::{collections::BTreeMap, time::Instant};

mod standings;

#[derive(Clone, Copy)]
pub enum Input<'a> {
    Preview(&'a Content),
    Live(&'a View),
    NoData,
}

pub type Prepare = fn(&Fields, &Frame, Input<'_>, &Catalog) -> Option<(Frame, Content)>;

pub struct Manifest {
    pub kind: &'static str,
    pub template: fn() -> mt_app::profile::schema::Template,
    pub resolve_settings: ResolveSettings,
    pub demand: fn(&Fields) -> Demand,
    pub prepare: Prepare,
}

inventory::collect!(Manifest);

#[derive(Debug, PartialEq, Eq)]
pub enum RegistrationError {
    Empty,
    Duplicate(&'static str),
}

pub struct Registry(BTreeMap<&'static str, &'static Manifest>);

impl Registry {
    pub fn manifests(&self) -> impl Iterator<Item = &'static Manifest> + '_ {
        self.0.values().copied()
    }

    pub fn built_in() -> Result<Self, RegistrationError> {
        Self::new(inventory::iter::<Manifest>)
    }

    pub fn new(
        manifests: impl IntoIterator<Item = &'static Manifest>,
    ) -> Result<Self, RegistrationError> {
        let mut registry = BTreeMap::new();
        for manifest in manifests {
            if manifest.kind.is_empty() {
                return Err(RegistrationError::Empty);
            }
            if registry.insert(manifest.kind, manifest).is_some() {
                return Err(RegistrationError::Duplicate(manifest.kind));
            }
        }
        Ok(Self(registry))
    }

    pub fn register(&self, screens: &mut Screens) {
        for manifest in self.0.values() {
            screens.register_type(
                manifest.kind,
                (manifest.template)(),
                manifest.resolve_settings,
            );
        }
    }

    pub fn project<'a>(
        &'a self,
        screens: &'a Screens,
        id: &ScreenId,
        now: Instant,
        hidden: bool,
    ) -> Projection<'a> {
        let widgets = if hidden {
            Vec::new()
        } else {
            screens.projection(id, now).unwrap_or_default()
        };
        Projection(
            widgets
                .into_iter()
                .filter_map(|widget| {
                    let manifest = self.0.get(widget.r#type.as_str())?;
                    let frame = Frame {
                        left: widget.frame.x as f32,
                        top: widget.frame.y as f32,
                        width: widget.frame.width as f32,
                        height: widget.frame.height as f32,
                    };
                    let appearance = appearance(&widget.settings);
                    if appearance.opacity <= 0.
                        || ![frame.left, frame.top, frame.width, frame.height]
                            .iter()
                            .all(|value| value.is_finite())
                        || frame.width <= 0.
                        || frame.height <= 0.
                    {
                        return None;
                    }
                    Some(Instance {
                        manifest,
                        id: &widget.id,
                        settings: &widget.settings,
                        frame,
                        appearance,
                    })
                })
                .collect(),
        )
    }

    pub fn preview(
        &self,
        kind: &str,
        settings: &Fields,
        frame: Frame,
        preview: &Content,
        catalog: &Catalog,
    ) -> Option<Item> {
        let manifest = self.0.get(kind)?;
        Instance {
            manifest,
            id: kind,
            settings,
            frame,
            appearance: appearance(settings),
        }
        .prepare(Input::Preview(preview), catalog)
    }
}

struct Instance<'a> {
    manifest: &'a Manifest,
    id: &'a str,
    settings: &'a Fields,
    frame: Frame,
    appearance: Appearance,
}

impl Instance<'_> {
    fn prepare(&self, input: Input<'_>, catalog: &Catalog) -> Option<Item> {
        let (frame, content) = (self.manifest.prepare)(self.settings, &self.frame, input, catalog)?;
        Some(Item {
            id: self.id.into(),
            frame,
            content,
            appearance: self.appearance,
        })
    }
}

/// Each projection uses one page and one snapshot. Hidden entries issue no presentation work.
pub struct Projection<'a>(Vec<Instance<'a>>);

impl Projection<'_> {
    pub fn demand(&self) -> Demand {
        self.0.iter().fold(Demand::default(), |union, instance| {
            union.union((instance.manifest.demand)(instance.settings))
        })
    }

    pub fn prepare(&self, input: Input<'_>, catalog: &Catalog) -> Vec<Item> {
        self.0
            .iter()
            .filter_map(|instance| instance.prepare(input, catalog))
            .collect()
    }
}

fn appearance(settings: &Fields) -> Appearance {
    Appearance {
        opacity: settings
            .get("opacity")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(1.)
            .clamp(0., 1.) as f32,
        background: settings
            .get("backgroundColor")
            .and_then(serde_json::Value::as_str)
            .and_then(parse_widget_color),
        border: settings
            .get("borderColor")
            .and_then(serde_json::Value::as_str)
            .and_then(parse_widget_color),
    }
}

pub fn parse_widget_color(value: &str) -> Option<u32> {
    if value == "transparent" {
        return Some(0);
    }
    if let Some(hex) = value.strip_prefix('#') {
        return match hex.len() {
            6 => u32::from_str_radix(hex, 16)
                .ok()
                .map(|rgb| (rgb << 8) | 255),
            8 => u32::from_str_radix(hex, 16).ok(),
            _ => None,
        };
    }
    let (channels, has_alpha) = value
        .strip_prefix("rgba(")
        .map(|channels| (channels, true))
        .or_else(|| value.strip_prefix("rgb(").map(|channels| (channels, false)))?;
    let parts: Vec<_> = channels
        .strip_suffix(')')?
        .split(',')
        .map(str::trim)
        .collect();
    let (red, green, blue, alpha) = match (parts.as_slice(), has_alpha) {
        ([red, green, blue, alpha], true) => (red, green, blue, alpha.parse::<f32>().ok()?),
        ([red, green, blue], false) => (red, green, blue, 1.),
        _ => return None,
    };
    if !alpha.is_finite() {
        return None;
    }
    Some(u32::from_be_bytes([
        red.parse().ok()?,
        green.parse().ok()?,
        blue.parse().ok()?,
        (alpha.clamp(0., 1.) * 255.).round() as u8,
    ]))
}

pub fn widget_color_with_opacity(color: u32, percent: u8) -> String {
    let [red, green, blue, _] = color.to_be_bytes();
    let alpha = f32::from(percent.min(100)) / 100.;
    format!("rgba({red},{green},{blue},{alpha})")
}

fn setting<T: for<'de> Deserialize<'de>>(settings: &Fields, key: &str, default: T) -> T {
    settings
        .get(key)
        .and_then(|value| T::deserialize(value).ok())
        .unwrap_or(default)
}

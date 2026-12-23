//! Preferences shared by the native settings window and HUD.
pub use crate::profile::schema::System as UnitSystem;
use crate::profile::{schema::Fields, Profile, Settings};
use mt_model::app::hotkeys::InteractHotkeyMode;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::io;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguagePreference {
    #[default]
    System,
    En,
    Es,
    Ru,
    Zh,
    De,
    Fr,
    #[serde(rename = "pt-BR")]
    PtBr,
}

impl LanguagePreference {
    pub const ALL: [Self; 8] = [
        Self::System,
        Self::En,
        Self::Es,
        Self::Ru,
        Self::Zh,
        Self::De,
        Self::Fr,
        Self::PtBr,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::En => "en",
            Self::Es => "es",
            Self::Ru => "ru",
            Self::Zh => "zh",
            Self::De => "de",
            Self::Fr => "fr",
            Self::PtBr => "pt-BR",
        }
    }

    pub fn resolve(self, system_locale: Option<&str>) -> Self {
        if self != Self::System {
            return self;
        }

        let locale = system_locale.unwrap_or_default();
        let primary = locale.split('-').next().unwrap_or_default();
        Self::ALL
            .into_iter()
            .filter(|language| *language != Self::System)
            .find(|language| {
                let tag = language.tag();
                tag.eq_ignore_ascii_case(locale) || tag.eq_ignore_ascii_case(primary)
            })
            .unwrap_or(Self::En)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HeaderAnimationMode {
    #[default]
    Auto,
    Wave,
    Holiday,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HolidayLightMode {
    #[default]
    Wave,
    Alternate,
    Twinkle,
    Breathe,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HolidayOptions {
    pub cursor_trail: bool,
    pub light_mode: HolidayLightMode,
    pub colored_lights: bool,
    pub ornaments: bool,
    pub edges_only: bool,
    pub snow: bool,
}

impl Default for HolidayOptions {
    fn default() -> Self {
        Self {
            cursor_trail: true,
            light_mode: HolidayLightMode::Wave,
            colored_lights: false,
            ornaments: true,
            edges_only: false,
            snow: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HudPreferences {
    pub hide_all_widgets: bool,
    pub hide_widgets_when_game_closed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellPreferences {
    pub language: LanguagePreference,
    pub units: UnitSystem,
    pub start_minimized: bool,
    pub header_animation: bool,
    pub header_animation_mode: HeaderAnimationMode,
    pub holiday_options: HolidayOptions,
    pub hud: HudPreferences,
    pub interact_behavior: InteractHotkeyMode,
    pub interact_seconds: u32,
}

impl Default for ShellPreferences {
    fn default() -> Self {
        Self {
            language: LanguagePreference::System,
            units: UnitSystem::Metric,
            start_minimized: false,
            header_animation: true,
            header_animation_mode: HeaderAnimationMode::Auto,
            holiday_options: HolidayOptions::default(),
            hud: HudPreferences::default(),
            interact_behavior: InteractHotkeyMode::Toggle,
            interact_seconds: 15,
        }
    }
}

fn read_field<T: DeserializeOwned>(value: &Value, key: &str, fallback: T) -> T {
    value
        .get(key)
        .and_then(|field| T::deserialize(field).ok())
        .unwrap_or(fallback)
}

fn write_change<T: PartialEq + Serialize>(fields: &mut Fields, key: &str, old: T, new: T) {
    if old != new {
        fields.insert(key.into(), json!(new));
    }
}

impl ShellPreferences {
    pub fn read(settings: &Settings) -> Self {
        let default = Self::default();
        let app = &settings.value()["app"];
        let holiday = &app["holidayOptions"];
        Self {
            language: read_field(app, "language", default.language),
            units: read_field(&settings.value()["units"], "system", default.units),
            start_minimized: read_field(app, "startMinimized", default.start_minimized),
            header_animation: read_field(app, "headerAnimation", default.header_animation),
            header_animation_mode: read_field(
                app,
                "headerAnimationMode",
                default.header_animation_mode,
            ),
            holiday_options: HolidayOptions {
                cursor_trail: read_field(
                    holiday,
                    "cursorTrail",
                    default.holiday_options.cursor_trail,
                ),
                light_mode: read_field(holiday, "lightMode", default.holiday_options.light_mode),
                colored_lights: read_field(
                    holiday,
                    "coloredLights",
                    default.holiday_options.colored_lights,
                ),
                ornaments: read_field(holiday, "ornaments", default.holiday_options.ornaments),
                edges_only: read_field(holiday, "edgesOnly", default.holiday_options.edges_only),
                snow: read_field(holiday, "snow", default.holiday_options.snow),
            },
            interact_behavior: read_field(app, "interactHotkeyMode", default.interact_behavior),
            interact_seconds: read_field(app, "interactAutoOffSeconds", default.interact_seconds),
            hud: HudPreferences {
                hide_all_widgets: read_field(app, "hideAllWidgets", default.hud.hide_all_widgets),
                hide_widgets_when_game_closed: read_field(
                    app,
                    "hideWidgetsWhenGameClosed",
                    default.hud.hide_widgets_when_game_closed,
                ),
            },
        }
    }

    /// Apply changes to the current in-memory profile, using its debounced writer.
    /// Flush the profile at lifecycle boundaries that need durable settings.
    pub fn persist(&self, profile: &mut Profile) -> io::Result<()> {
        let current = profile
            .settings()
            .map_err(|error| io::Error::new(error.kind(), error.to_string()))?;
        let previous = Self::read(current);
        if *self == previous {
            return Ok(());
        }

        let mut next = current.value().clone();
        let units = next["units"]
            .as_object_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid profile units"))?;
        write_change(units, "system", previous.units, self.units);
        let app = next["app"]
            .as_object_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid profile app"))?;
        write_change(app, "language", previous.language, self.language);
        write_change(
            app,
            "startMinimized",
            previous.start_minimized,
            self.start_minimized,
        );
        write_change(
            app,
            "headerAnimation",
            previous.header_animation,
            self.header_animation,
        );
        write_change(
            app,
            "headerAnimationMode",
            previous.header_animation_mode,
            self.header_animation_mode,
        );
        write_change(
            app,
            "hideAllWidgets",
            previous.hud.hide_all_widgets,
            self.hud.hide_all_widgets,
        );
        write_change(
            app,
            "hideWidgetsWhenGameClosed",
            previous.hud.hide_widgets_when_game_closed,
            self.hud.hide_widgets_when_game_closed,
        );

        write_change(
            app,
            "interactHotkeyMode",
            previous.interact_behavior,
            self.interact_behavior,
        );
        write_change(
            app,
            "interactAutoOffSeconds",
            previous.interact_seconds,
            self.interact_seconds,
        );

        if previous.holiday_options != self.holiday_options {
            let old = previous.holiday_options;
            let new = self.holiday_options;
            let mut holiday = app
                .get("holidayOptions")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            write_change(
                &mut holiday,
                "cursorTrail",
                old.cursor_trail,
                new.cursor_trail,
            );
            write_change(&mut holiday, "lightMode", old.light_mode, new.light_mode);
            write_change(
                &mut holiday,
                "coloredLights",
                old.colored_lights,
                new.colored_lights,
            );
            write_change(&mut holiday, "ornaments", old.ornaments, new.ornaments);
            write_change(&mut holiday, "edgesOnly", old.edges_only, new.edges_only);
            write_change(&mut holiday, "snow", old.snow, new.snow);
            app.insert("holidayOptions".into(), Value::Object(holiday));
        }

        profile.update(Settings::checked(next)?)
    }
}

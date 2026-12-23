pub use fluent_bundle::FluentArgs;
use fluent_bundle::{FluentBundle, FluentResource};
use icu_decimal::DecimalFormatter;
use icu_locale_core::Locale;
use std::rc::Rc;
use unic_langid::LanguageIdentifier;

pub mod theme {
    pub const EDGE: u32 = 0x2a2c32;
    pub const MUTED: u32 = 0x8b8e98;
    pub const WHITE: u32 = 0xe0e0e0;
    pub const RAISED: u32 = 0x1c1d22;
    pub const CARD: u32 = 0x15161a;
    pub const BACKGROUND: u32 = 0x0d0e12;
    pub const SIDEBAR: u32 = 0x111216;
    pub const ELEVATED: u32 = 0x1d1f25;
    pub const TRACK: u32 = 0x414349;
    pub const TRACK_SUNKEN: u32 = 0x0a0b0e;
    pub const SUNKEN: u32 = 0x060709;
    pub const SUNKEN_EDGE: u32 = 0xffffff0b;
    pub const TEXT_DIM: u32 = 0x5e626d;
    pub const DANGER_SOFT: u32 = 0x3a1c1f;
}

type Messages = FluentBundle<FluentResource>;

fn bundle(tag: &str, resources: [&str; 2]) -> Messages {
    let locale = tag.parse::<LanguageIdentifier>().unwrap_or_default();
    let mut messages = FluentBundle::new(vec![locale]);
    messages.set_use_isolating(false);
    for source in resources {
        let resource =
            FluentResource::try_new(source.to_owned()).unwrap_or_else(|(partial, errors)| {
                eprintln!("{tag}: {errors:?}");
                partial
            });
        if let Err(errors) = messages.add_resource(resource) {
            eprintln!("{tag}: {errors:?}");
        }
    }
    messages
}

macro_rules! languages {
    ($($variant:ident => $tag:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Language { $($variant),+ }

        impl Language {
            pub const ALL: &[Self] = &[$(Self::$variant),+];

            pub fn tag(self) -> &'static str {
                match self { $(Self::$variant => $tag),+ }
            }

            pub fn from_tag(tag: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|language| language.tag() == tag)
            }

            fn resources(self) -> [&'static str; 2] {
                match self {
                    $(Self::$variant => [
                        include_str!(concat!("../locales/", $tag, "/main-app.ftl")),
                        include_str!(concat!("../locales/", $tag, "/widgets.ftl")),
                    ]),+
                }
            }

            fn messages(self) -> Rc<Messages> {
                match self {
                    $(Self::$variant => {
                        thread_local! {
                            static DATA: Rc<Messages> = Rc::new(bundle($tag,Language::$variant.resources()));
                        }
                        DATA.with(Rc::clone)
                    }),+
                }
            }
        }
    }
}
languages!(En => "en", Ru => "ru", Zh => "zh", De => "de", Es => "es", Fr => "fr", PtBr => "pt-BR");

pub struct Catalog {
    language: Language,
    messages: Rc<Messages>,
    numbers: Option<DecimalFormatter>,
}
impl Catalog {
    pub fn new(language: Language) -> Self {
        let locale = language.tag().parse::<Locale>().unwrap_or(Locale::UNKNOWN);
        Self {
            language,
            messages: language.messages(),
            numbers: DecimalFormatter::try_new(locale.into(), Default::default()).ok(),
        }
    }
    pub fn language(&self) -> Language {
        self.language
    }
    pub fn number(&self, value: &fixed_decimal::Decimal) -> String {
        self.numbers.as_ref().map_or_else(
            || value.to_string(),
            |formatter| formatter.format(value).to_string(),
        )
    }

    pub fn format(&self, key: &str, args: &FluentArgs<'_>) -> String {
        let id = if let Some(path) = key.strip_prefix("widgets:") {
            format!("widgets-{path}")
        } else {
            format!("main-app-{key}")
        }
        .replace('.', "-");
        let render = |messages: &Messages| {
            let pattern = messages.get_message(&id)?.value()?;
            let mut errors = vec![];
            let output = messages.format_pattern(pattern, Some(args), &mut errors);
            errors.is_empty().then(|| output.into_owned())
        };
        render(&self.messages)
            .or_else(|| render(&Language::En.messages()))
            .unwrap_or_else(|| key.to_owned())
    }
    pub fn text(&self, key: &str) -> String {
        self.format(key, &FluentArgs::new())
    }
    pub fn count(&self, key: &str, count: u32) -> String {
        let mut args = FluentArgs::new();
        args.set("count", count);
        self.format(key, &args)
    }
}
#[derive(Clone, Copy)]
pub enum Units {
    Metric,
    Imperial,
}
impl Units {
    pub fn speed(self, mps: f64) -> String {
        let (factor, label) = match self {
            Self::Metric => (3.6, "KM/H"),
            Self::Imperial => (2.23694, "MPH"),
        };
        format!("{} {label}", (mps * factor).round())
    }
    pub fn fuel(self, litres: f64) -> String {
        match self {
            Self::Metric => format!("{litres:.2} L"),
            Self::Imperial => format!("{:.2} gal", litres * 0.264172),
        }
    }
    pub fn temperature(self, celsius: f64) -> String {
        match self {
            Self::Metric => format!("{celsius:.1} °C"),
            Self::Imperial => format!("{:.1} °F", celsius * 1.8 + 32.),
        }
    }
    pub fn distance(self, meters: f64) -> String {
        match self {
            Self::Metric => format!("{meters:.1} m"),
            Self::Imperial => format!("{:.1} ft", meters * 3.28084),
        }
    }
}

#[test]
fn translated_counts() {
    let catalog = Catalog::new(Language::Ru);
    assert_eq!(catalog.count("widgetsPage.widgetsCount", 22), "22 виджета");
}

#[test]
fn locales_and_units() {
    for language in Language::ALL {
        let catalog = Catalog::new(*language);
        assert!(catalog.numbers.is_some());
        for namespace in language.resources() {
            assert!(
                FluentResource::try_new(namespace.to_owned()).is_ok(),
                "{language:?}"
            );
        }
        assert!(
            catalog
                .count("widgetsPage.widgetsCount", 2)
                .starts_with('2')
        );
    }
    assert_eq!(
        Catalog::new(Language::Zh).count("widgetsPage.widgetsCount", 3),
        "3 个小组件"
    );
    assert_eq!(
        Catalog::new(Language::De).number(&"12.5".parse().unwrap()),
        "12,5"
    );
    assert_eq!(Units::Imperial.speed(10.), "22 MPH");
    assert_eq!(Units::Metric.speed(10.), "36 KM/H");
    assert_eq!(Units::Imperial.fuel(10.), "2.64 gal");
    assert_eq!(Units::Imperial.temperature(20.), "68.0 °F");
    assert_eq!(Units::Imperial.distance(10.), "32.8 ft");
}

#[test]
fn shell_messages_exist_in_every_language() {
    for language in Language::ALL {
        let messages = language.messages();
        assert_eq!(Language::from_tag(language.tag()), Some(*language));
        for key in [
            "trayShow",
            "trayExit",
            "exitTitle",
            "exitDescription",
            "cancel",
            "hideToTray",
        ] {
            let id = format!("main-app-shell-{key}");
            assert!(
                messages.get_message(&id).is_some(),
                "{} {id}",
                language.tag()
            );
        }
    }
}

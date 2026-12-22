pub use mt_screen::standings::{load_fonts, Panel};

pub fn load(scenario: &str, frame: u8, zoom: f32) -> anyhow::Result<Panel> {
    macro_rules! capture {
        ($name:literal) => {
            include_str!(concat!("../assets/standings/", $name, ".json"))
        };
    }
    mt_presentation::standings::Panel::from_capture(
        match scenario {
            "default" => capture!("default"),
            "with-all-columns" => capture!("with-all-columns"),
            "minimal-columns" => capture!("minimal-columns"),
            "tauri" => capture!("tauri"),
            _ => anyhow::bail!("Unknown Standings scenario {scenario}"),
        },
        frame,
        zoom,
    )
    .map(Panel)
}

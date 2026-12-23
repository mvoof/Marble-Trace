//! Layout prototype for the four captured Standings views. All geometry is in
//! logical pixels. The fixture scale and user zoom are independent of Windows DPI.
use anyhow::Result;
use gpui::{
    div, img, prelude::*, px, rgb, rgba, svg, App, AssetSource, Context, Div, FontWeight, Image,
    ImageFormat, Window,
};
use gpui_kit_assets::{icon_assets, IconName};
use mt_presentation::standings::{Bar, HeaderPresentation, NoData, Panel as Data, Row, Track};
use std::{borrow::Cow, sync::Arc};

const INTER: &str = "Inter MT 800";
const MONO: &str = "JetBrains Mono MT 700";
const HEAVY: &str = "JetBrains Mono MT 800";
const MEDIUM: &str = "JetBrains Mono MT 600";
const WHITE: u32 = 0xffffff;
const MUTED: u32 = 0x7e828a;
const GOLD: u32 = 0xf5c518;
const RULE: u32 = 0x1c1e24;

pub fn load_fonts(app: &App) -> Result<()> {
    app.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../../../apps/desktop/assets/inter600.ttf")),
        Cow::Borrowed(include_bytes!("../../../apps/desktop/assets/inter700.ttf")),
        Cow::Borrowed(include_bytes!("../../../apps/desktop/assets/inter800.ttf")),
        Cow::Borrowed(include_bytes!(
            "../../../apps/desktop/assets/jetbrains-mono600.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../apps/desktop/assets/jetbrains-mono700.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../apps/desktop/assets/jetbrains-mono800.ttf"
        )),
    ])
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Panel(pub Data);

impl std::ops::Deref for Panel {
    type Target = Data;

    fn deref(&self) -> &Data {
        &self.0
    }
}

impl std::ops::DerefMut for Panel {
    fn deref_mut(&mut self) -> &mut Data {
        &mut self.0
    }
}

struct Table<'a>(&'a Data, bool);

impl std::ops::Deref for Table<'_> {
    type Target = Data;

    fn deref(&self) -> &Data {
        self.0
    }
}

impl Table<'_> {
    fn rect(&self, left: f32, top: f32, width: f32, height: f32) -> Div {
        div()
            .absolute()
            .left(px(left * self.scale))
            .top(px(top * self.scale))
            .w(px(width * self.scale))
            .h(px(height * self.scale))
    }

    fn text(&self, value: &str, size: f32, font: &'static str, color: u32) -> Div {
        div()
            .flex_none()
            .font_family(font)
            .text_size(px(size * self.scale))
            .line_height(px((size + 2.) * self.scale))
            .text_color(rgb(color))
            .whitespace_nowrap()
            .child(value.to_owned())
    }

    fn chip(&self, width: f32, height: f32, fill: u32) -> Div {
        div()
            .flex_none()
            .flex()
            .justify_center()
            .items_center()
            .w(px(width * self.scale))
            .h(px(height * self.scale))
            .bg(rgb(fill))
            .rounded(px(3. * self.scale))
    }

    fn bar(&self, bar: &Bar, header: bool, width: f32) -> Div {
        let height = bar.bounds[3] * self.zoom / self.scale;
        let mut strip = self
            .rect(0., bar.bounds[1] * self.zoom / self.scale, width, height)
            .when(!self.1, |strip| strip.bg(rgba(0x1b1d20cd)))
            .border_color(rgb(0x282b33));
        let parts: Vec<_> = bar.text.lines().collect();
        let narrow = self.data.header.is_none();
        let top = if narrow { 6. } else { (height - 21.) / 2. };
        let gold = 0x665523;
        let teal = 0x11564c;
        let blue = 0x263e65;
        let pairs = if header {
            strip = strip
                .border_b_1()
                .child(
                    self.rect(0., 1., width, height)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.text(parts[5], 14.5, INTER, WHITE)),
                )
                .child(
                    self.rect(10., top + 1., 44., 18.)
                        .bg(rgb(teal))
                        .rounded(px(3. * self.scale))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.text(parts[0], 11., INTER, 0xe5e7eb)),
                );
            vec![
                (60., top, 55., 29., blue, 1),
                (150., top, 33., 35., gold, 3),
                (width - 215., top, 38., 53., teal, 6),
                (width - 118., top, 37., 71., gold, 8),
            ]
        } else {
            strip = strip.border_t_1();
            let (left, second) = if narrow {
                (10., top + 28.)
            } else {
                (width - 139., top)
            };
            vec![
                (10., top, 29., 53., gold, 0),
                (98., top, 46., 53., blue, 2),
                (204., top, 57., 35., gold, 4),
                (302., top, 47., 65., gold, 6),
                (left, second, 29., 23., gold, 8),
                (left + 58., second, 30., 41., gold, 10),
            ]
        };
        for (left, top, lead, value, fill, index) in pairs {
            let label = parts[index];
            let reading = match label {
                "INC" => parts[index + 1..].concat(),
                "TIME" => format!("00:04:{:02}", 10 - self.frame),
                _ => parts[index + 1].to_owned(),
            };
            strip = strip.child(
                self.rect(left, top, lead + value, 20.)
                    .bg(rgb(fill))
                    .rounded(px(3. * self.scale))
                    .child(
                        self.rect(0., 0., lead, 20.)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.text(label, 9., INTER, 0xe5e7eb)),
                    )
                    .child(
                        self.rect(lead, 1., value - 1., 18.)
                            .rounded_tr(px(2. * self.scale))
                            .rounded_br(px(2. * self.scale))
                            .bg(rgb(0x111317))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.text(
                                &reading,
                                10.,
                                HEAVY,
                                if label == "TIME" { GOLD } else { WHITE },
                            )),
                    ),
            );
        }
        strip
    }

    fn cell(&self, track: &Track, height: f32) -> Div {
        let cell = self
            .rect(track.left, 0., track.width, height)
            .flex()
            .items_center()
            .overflow_hidden()
            .px(px(4. * self.scale));
        match track.label.as_str() {
            "DRIVER" => cell.px_0().border_r_1().border_color(rgb(RULE)),
            "±IR" => cell.justify_center().border_r_1().border_color(rgb(RULE)),
            "INT" | "BEST" if self.data.header.is_some() => {
                cell.justify_end().border_r_1().border_color(rgb(RULE))
            }
            "#" | "GAP" | "LAST" | "BEST" | "IR" => cell.justify_end(),
            _ => cell.justify_center(),
        }
    }

    fn reading<'a>(&self, index: usize, label: &str, value: &'a str) -> &'a str {
        match (self.frame, index, label) {
            (1, 1, "DRIVER") => "Driver 35 van der Meer-Silverstone Junior",
            (1, 1, "LAST") => "1:29.999",
            (1, 1, "GAP") => "9.9",
            (2, 1, "LAST") => "1:30.000",
            (2, 1, "GAP") => "10.0",
            (3, 1, "LAST" | "GAP" | "INT" | "BEST") => "-",
            _ => value,
        }
    }

    fn row(&self, index: usize, row: &Row, width: f32, app: &App) -> Div {
        let color =
            u32::from_str_radix(row.class_color.trim_start_matches('#'), 16).unwrap_or(WHITE);
        let mut line = self
            .rect(0., row.bounds[1] * self.zoom / self.scale, width, 25.)
            .when(!self.1 || row.player, |line| {
                line.bg(rgba(if row.player {
                    0x685719dc
                } else if index.is_multiple_of(2) {
                    0x121317d1
                } else {
                    0x1a1b1fcd
                }))
            })
            .border_b_1()
            .border_color(rgb(0x1e2025));
        if row.player {
            for edge in [0., 23.] {
                line = line.child(self.rect(0., edge, width, 1.).bg(rgba(0xf5c5183d)));
            }
        }
        line = line.child(self.rect(0., 0., 3., 24.).bg(rgb(color)));
        for (track, source) in self.tracks.iter().zip(&row.cells) {
            let label = track.label.as_str();
            let value = self.reading(index, label, source);
            let cell = self.cell(track, 24.);
            let cell = match label {
                "POS" => cell.px_0().justify_start().child(self.text(
                    value,
                    13.,
                    HEAVY,
                    if row.player { GOLD } else { WHITE },
                )),
                "#" => cell.child(self.chip(30., 18., color).child(self.text(
                    value,
                    12.,
                    HEAVY,
                    if color == 0xffd259 { 0x101010 } else { WHITE },
                ))),
                "FLAG" => cell.child(
                    img(flag(row.flag.as_deref().unwrap_or_default()))
                        .w(px(17. * self.scale))
                        .h(px(13. * self.scale)),
                ),
                "DRIVER" => {
                    let space = px((if row.radio { 170. } else { 190. }) * self.scale);
                    let (visible, _) = app
                        .text_system()
                        .line_wrapper(gpui::font(INTER), px(13. * self.scale))
                        .truncate_line(
                            value.to_owned().into(),
                            space,
                            "…",
                            &[],
                            gpui::TruncateFrom::End,
                        );
                    let mut name = cell.child(
                        self.text(&visible, 13., INTER, WHITE)
                            .w(space)
                            .overflow_hidden(),
                    );
                    if row.radio {
                        name =
                            name.child(self.rect(175., 5., 14., 14.).child(img(mic()).size_full()));
                    }
                    name
                }
                "SR" => {
                    let (grade, rating) = value.split_once('\n').unwrap_or(("-", "-"));
                    let (fill, body) = match grade {
                        "B" => (0x10b981, 0x12604e),
                        "C" => (0xf59e0b, 0x795b16),
                        _ => (0xf97316, 0x7c4d19),
                    };
                    cell.child(
                        self.chip(50., 18., body)
                            .child(
                                self.rect(0., 0., 15., 18.)
                                    .bg(rgb(fill))
                                    .rounded_l(px(3. * self.scale))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(self.text(grade, 11., HEAVY, WHITE)),
                            )
                            .child(
                                self.rect(15., 0., 35., 18.)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(self.text(rating, 11., HEAVY, WHITE)),
                            ),
                    )
                }
                "IR" => cell.child(
                    self.chip(37., 18., 0xe5e7eb)
                        .child(self.text(value, 11., MONO, 0x0e1013)),
                ),
                "GAP" if value == "LDR" => cell.child(
                    self.chip(31., 18., 0x382b14)
                        .border_1()
                        .border_color(rgb(0x795a17))
                        .child(self.text(value, 11., MONO, 0xe5b822)),
                ),
                "BEST" if value != "-" => {
                    let (fill, ink, edge) = if row.class_best {
                        (0x2b174d, 0xc49bff, 0x7944b5)
                    } else {
                        (0x181b20, 0xe5e7eb, 0x262932)
                    };
                    cell.child(
                        self.chip(63., 18., fill)
                            .border_1()
                            .border_color(rgb(edge))
                            .child(self.text(value, 11., MEDIUM, ink)),
                    )
                }
                "BRAND" => cell.child(
                    self.chip(28., 18., 0x181b20)
                        .border_1()
                        .border_color(rgb(0x262932))
                        .child(self.text(value, 9., MEDIUM, MUTED)),
                ),
                "TIRE" => {
                    let ink = match value {
                        "W" => 0x3b82f6,
                        "M" => 0xeab308,
                        "S" => 0xef4444,
                        _ => WHITE,
                    };
                    cell.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(14. * self.scale))
                            .rounded_full()
                            .border_1()
                            .border_color(rgba(ink << 8 | 0x88))
                            .bg(rgba(ink << 8 | 0x1a))
                            .child(self.text(value, 9., MONO, ink)),
                    )
                }
                "±" => cell.child(self.text(value, 12., MEDIUM, MUTED)),
                "±IR" => cell.child(self.text(value, 12., MEDIUM, WHITE)),
                _ if value == "-" => cell
                    .justify_center()
                    .child(self.text(value, 12., MONO, 0x52565e)),
                _ => cell.child(self.text(
                    value,
                    12.,
                    if matches!(label, "GAP" | "LAPS") {
                        MEDIUM
                    } else {
                        MONO
                    },
                    WHITE,
                )),
            };
            line = line.child(cell);
        }
        line
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, context: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        if size.width <= px(0.) || size.height <= px(0.) {
            return div();
        }
        Table(&self.0, false).render(context, true)
    }
}

pub(crate) fn render(data: &Data, app: &App, custom_background: bool) -> Div {
    Table(data, custom_background).render(app, false)
}

icon_assets!(WaitingIcons, [Users, Gauge, Clock]);

pub(crate) fn no_data(data: NoData, scale: f32) -> Div {
    let font = |size| px(size * data.font_scale * scale);
    let chip =
        |label: &'static str, value: &'static str, symbol: IconName, lead: u32, edge: u32| {
            let semantic = data.header == HeaderPresentation::Semantic;
            let plain = data.header == HeaderPresentation::Text;
            let label_color = if plain { MUTED } else { 0xe5e7eb };
            let face = div()
                .flex()
                .items_center()
                .justify_center()
                .py(px(2. * scale))
                .px(px(if plain { 0. } else { 6. * scale }))
                .line_height(font(14.))
                .text_size(font(9.))
                .font_family("Inter")
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(label_color))
                .when(!plain, |face| {
                    face.bg(rgb(if semantic { lead } else { 0x181b20 }))
                })
                .when_else(
                    data.icon_labels,
                    |face| {
                        face.children(WaitingIcons.load(&symbol.path()).ok().flatten().map(
                            |bytes| {
                                svg()
                                    .data(&bytes)
                                    .size(px(12. * scale))
                                    .text_color(rgb(label_color))
                            },
                        ))
                    },
                    |face| face.child(label),
                );
            let reading = div()
                .flex()
                .items_center()
                .justify_center()
                .py(px(2. * scale))
                .px(px(if plain { 0. } else { 8. * scale }))
                .font_family(HEAVY)
                .line_height(font(14.))
                .text_size(font(10.))
                .text_color(rgb(if label == "TIME" && semantic {
                    GOLD
                } else {
                    WHITE
                }))
                .child(value);

            div()
                .flex()
                .flex_shrink_0()
                .items_stretch()
                .overflow_hidden()
                .rounded(px(3. * scale))
                .when(plain, |row| row.gap(px(6. * scale)))
                .when(!plain, |row| {
                    row.border_1()
                        .border_color(rgb(if semantic { edge } else { 0x252830 }))
                        .bg(rgb(0x111317))
                })
                .child(face)
                .child(reading)
        };
    div()
        .size_full()
        .flex()
        .flex_col()
        .when(
            data.driver_count || data.strength_of_field || data.session_time,
            |panel| {
                panel.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(4. * scale))
                        .px(px(10. * scale))
                        .py(px(6. * scale))
                        .border_b_1()
                        .border_color(rgb(0x282b33))
                        .bg(rgba(0xffffff06))
                        .when(data.driver_count || data.strength_of_field, |bar| {
                            bar.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6. * scale))
                                    .when(data.driver_count, |row| {
                                        row.child(chip(
                                            "DRIVERS",
                                            "0",
                                            IconName::Users,
                                            0x284370,
                                            0x294571,
                                        ))
                                    })
                                    .when(data.strength_of_field, |row| {
                                        row.child(chip(
                                            "SOF",
                                            "\u{2014}",
                                            IconName::Gauge,
                                            0x63521c,
                                            0x5d4819,
                                        ))
                                    }),
                            )
                        })
                        .when(data.session_time, |bar| {
                            bar.child(div().ml_auto().child(chip(
                                "TIME",
                                "+00:00:00",
                                IconName::Clock,
                                0x63521c,
                                0x5d4819,
                            )))
                        }),
                )
            },
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .justify_center()
                .items_center()
                .font_family("Inter")
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(font(13.))
                .text_color(rgba(0xffffff8c))
                .child("NO DATA"),
        )
}

impl Table<'_> {
    fn render(&self, app: &App, centered: bool) -> Div {
        let width = self.data.panel[2] * self.zoom / self.scale;
        let mut table = div()
            .relative()
            .flex_none()
            .w(px(width * self.scale))
            .h(px(self.data.panel[3] * self.zoom))
            .rounded(px(3. * self.scale))
            .overflow_hidden();
        // D3D11 in GPUI 0.2.2 adds alpha for overlapping quads. Each band
        // therefore carries the combined CSS plate and tint in a single fill.
        let bottom = self
            .data
            .rows
            .last()
            .map_or(0., |last| last.bounds[1] + last.bounds[3]);
        let unit = self.zoom / self.scale;
        if !self.live && !self.1 {
            table = table.child(
                self.rect(
                    0.,
                    bottom * unit,
                    width,
                    (self.data.footer.bounds[1] - bottom) * unit,
                )
                .bg(rgba(0x15161acc)),
            );
        }
        if let Some(header) = &self.data.header {
            table = table.child(self.bar(header, true, width));
        }
        if let Some(columns) = &self.data.columns {
            let height = columns.bounds[3] * self.zoom / self.scale;
            let mut labels = self
                .rect(
                    0.,
                    columns.bounds[1] * self.zoom / self.scale,
                    width,
                    height,
                )
                .when(!self.1, |labels| labels.bg(rgba(0x111215d4)))
                .border_b_1()
                .border_color(rgb(0x282b33));
            for track in &self.tracks {
                let mut cell = self.cell(track, height - 1.);
                if track.label == "IR" {
                    cell = cell.justify_center();
                }
                if track.label == "DELTA" {
                    cell = cell.justify_end();
                }
                if track.label == "DRIVER" {
                    cell = cell.pl(px(4. * self.scale));
                }
                if track.label != "FLAG" {
                    cell = cell.child(self.text(&track.label, 10., MEDIUM, MUTED));
                }
                labels = labels.child(cell);
            }
            table = table.child(labels);
        }
        for (index, row) in self.data.rows.iter().enumerate() {
            table = table.child(self.row(index, row, width, app));
        }
        if self.live {
            return table;
        }
        let table = table.child(self.bar(&self.data.footer, false, width));
        if !centered {
            return table;
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(table)
    }
}

fn flag(code: &str) -> Arc<Image> {
    macro_rules! flags {
        ($($country:literal),*)=>{match code {
            $(concat!("fi-",$country)=>include_bytes!(concat!("../../../apps/desktop/assets/flags/",$country,".png")).as_slice(),)*
            _=>&[],
        }}
    }
    Arc::new(Image::from_bytes(
        ImageFormat::PNG,
        flags!("au", "be", "br", "ca", "de", "fi", "gb", "jp", "nl", "us").to_vec(),
    ))
}

fn mic() -> Arc<Image> {
    Arc::new(Image::from_bytes(
        ImageFormat::PNG,
        include_bytes!("../../../apps/desktop/assets/mic.png").to_vec(),
    ))
}

#[cfg(test)]
fn load(scenario: &str, frame: u8, zoom: f32) -> Result<Panel> {
    macro_rules! capture {
        ($name:literal) => {
            include_str!(concat!(
                "../../../apps/desktop/assets/standings/",
                $name,
                ".json"
            ))
        };
    }
    Data::from_capture(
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
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn captured_grids_fit_and_keep_the_player_and_class_bests() -> Result<()> {
        for (scenario, count, rows) in [
            ("default", 16, 16),
            ("minimal-columns", 5, 17),
            ("with-all-columns", 15, 16),
            ("tauri", 15, 15),
        ] {
            let view = load(scenario, 0, 1.)?;
            assert_eq!(view.tracks.len(), count);
            assert_eq!(view.data.rows.len(), rows);
            // The captured frame insets consume four pixels of the trailing padding.
            let last = &view.tracks[count - 1];
            assert!(((last.left + last.width + 6.) * view.scale - view.data.panel[2]).abs() < 0.1);
            let player = &view.data.rows[rows - 1];
            assert!(player.player);
            assert_eq!(&player.cells[..2], ["19", "22"]);
            assert_eq!(
                view.data.rows.iter().filter(|row| row.class_best).count(),
                3
            );
        }
        Ok(())
    }

    #[test]
    fn settings_round_trip_preserves_playback_and_cell_alignment() -> Result<()> {
        let mut panel = load("default", 2, 1.)?;
        let original = panel.data.panel;
        let mut hidden = [false; 16];
        hidden[3] = true;
        hidden[9] = true;
        let interval = panel.data.rows[0].cells[10].clone();
        let capture = load("default", panel.frame, 1.)?.0;
        panel.configure(capture, false, &hidden, 1.25)?;
        assert_eq!(panel.tracks[8].label, "INT");
        assert_eq!(panel.data.rows[0].cells[8], interval);
        assert_eq!(panel.data.panel[3], original[3] - 26.);
        assert_eq!(panel.scale, 1.25);
        let capture = load("default", panel.frame, 1.)?.0;
        panel.configure(capture, true, &[false; 16], 1.)?;
        assert_eq!(panel.data.panel, original);
        assert_eq!(panel.frame, 2);
        assert_eq!(panel.tracks[9].left, 569.);
        assert!(panel.data.columns.is_some());
        Ok(())
    }

    #[test]
    fn frames_change_values_without_moving_tracks() -> Result<()> {
        let mut view = load("default", 0, 1.2)?;
        for (frame, expected) in ["1.8", "9.9", "10.0", "-"].into_iter().enumerate() {
            view.frame = frame as u8;
            let gap = &view.tracks[9];
            assert_eq!(
                Table(&view.0, false).reading(1, &gap.label, &view.data.rows[1].cells[9]),
                expected
            );
            assert_eq!((gap.left, gap.width), (569., 58.));
        }
        Ok(())
    }
}

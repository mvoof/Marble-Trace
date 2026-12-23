use super::{setting, Input, Manifest};
use mt_app::profile::schema::{Fields, Size, Template, Widget};
use mt_computations::ProcessorId;
use mt_design::Catalog;
use mt_presentation::{
    standings::{Bar, Capture, HeaderPresentation, NoData, Panel, Row, Track},
    Content, Frame,
};
use mt_telemetry::native::{Demand, Products, Table};
use std::{collections::HashMap, sync::Arc};

const DESIGN_WIDTH: f32 = 1002.;
const DESIGN_HEIGHT: f32 = 500.;
const ROW_HEIGHT: f32 = 25.;

const WIDTHS: [f32; 16] = [
    28., 48., 46., 30., 200., 58., 45., 50., 36., 58., 58., 73., 58., 86., 44., 38.,
];
const LABELS: [&str; 16] = [
    "POS", "#", "±", "FLAG", "DRIVER", "SR", "IR", "±IR", "LAPS", "GAP", "INT", "LAST", "DELTA",
    "BEST", "BRAND", "TIRE",
];
const COLUMNS: [&str; 16] = [
    "showPosition",
    "showCarNumber",
    "showPosChange",
    "showCountryFlag",
    "showDriverName",
    "showLicBadge",
    "showIRating",
    "showIrChange",
    "showLapsCompleted",
    "showGap",
    "showInterval",
    "showLastLap",
    "showLapDelta",
    "showBestLap",
    "showBrand",
    "showTire",
];

struct Settings {
    headers: bool,
    columns: [bool; COLUMNS.len()],
    name_width: f32,
    font_scale: f32,
    live_positions: bool,
    hide_retired: bool,
}

impl Settings {
    fn read(fields: &Fields) -> Self {
        Self {
            headers: setting(fields, "showColumnHeaders", true),
            columns: COLUMNS.map(|key| setting(fields, key, key != "showCountryFlag")),
            name_width: setting(fields, "nameColumnWidth", 200_f32).clamp(100., 400.),
            font_scale: setting(fields, "fontScale", 1_f32).clamp(0.5, 2.),
            live_positions: setting(fields, "useLivePositions", true),
            hide_retired: setting(fields, "hideRetiredDrivers", false),
        }
    }

    fn width(&self) -> f32 {
        let hidden = self
            .columns
            .iter()
            .zip(WIDTHS)
            .filter(|(shown, _)| !**shown)
            .map(|(_, width)| width + 2.)
            .sum::<f32>();
        DESIGN_WIDTH - hidden
            + if self.columns[4] {
                self.name_width - WIDTHS[4]
            } else {
                0.
            }
    }

    fn panel(&self, mut panel: Panel) -> Option<Panel> {
        if panel.tracks.len() != COLUMNS.len() {
            return None;
        }
        for (index, enabled) in self.columns.iter().enumerate().rev() {
            if !enabled {
                let removed = panel.tracks.remove(index).width + 2.;
                panel.data.panel[2] -= removed;
                for track in &mut panel.tracks[index..] {
                    track.left -= removed;
                }
                for row in &mut panel.data.rows {
                    row.cells.remove(index);
                }
            }
        }
        if let Some(index) = panel
            .tracks
            .iter()
            .position(|track| track.label == "DRIVER")
        {
            let change = self.name_width - panel.tracks[index].width;
            panel.tracks[index].width = self.name_width;
            for track in &mut panel.tracks[index + 1..] {
                track.left += change;
            }
            panel.data.panel[2] += change;
        }
        if !self.headers {
            let height = panel.data.columns.take()?.bounds[3];
            panel.data.panel[3] -= height;
            panel.data.footer.bounds[1] -= height;
            for row in &mut panel.data.rows {
                row.bounds[1] -= height;
            }
        }
        Some(panel)
    }
}

fn size(width: f32, height: f32) -> Size {
    Size {
        width: width.into(),
        height: height.into(),
        extra: Fields::new(),
    }
}

fn template() -> Template {
    let width = Settings::read(&Fields::new()).width();
    Template {
        enabled: true,
        size: size(width, DESIGN_HEIGHT),
        design: Some(size(width, DESIGN_HEIGHT)),
        settings: Fields::new(),
    }
}

fn resolve(widget: &Widget, next: &mut Fields) -> Option<Size> {
    let previous = Settings::read(&widget.settings).width();
    let updated = Settings::read(next).width();
    Some(size(
        widget.frame.width as f32 * updated / previous,
        widget.frame.height as f32,
    ))
}

fn demand(_: &Fields) -> Demand {
    Demand {
        products: Products::default().with(ProcessorId::DriverEntries),
        ..Demand::default()
    }
}

fn prepare(
    fields: &Fields,
    frame: &Frame,
    input: Input<'_>,
    _: &Catalog,
) -> Option<(Frame, Content)> {
    let settings = Settings::read(fields);
    let (mut panel, field) = match input {
        Input::Preview(Content::Standings(data)) => (settings.panel(data.as_ref().clone())?, None),
        Input::Live(view) => {
            let field = view
                .computed
                .as_ref()
                .and_then(|computed| computed.0.field.as_deref());
            let Some(field) = field.filter(|field| !field.rows.is_empty()) else {
                return Some(prepare_no_data(fields, *frame, &settings));
            };

            (settings.panel(empty_panel())?, Some(field))
        }
        Input::NoData => return Some(prepare_no_data(fields, *frame, &settings)),
    };
    let zoom = (frame.width / panel.data.panel[2]).clamp(0.1, 4.) * settings.font_scale;
    panel.fit(zoom);
    if let Some(field) = field {
        live_rows(&mut panel, &settings, field, frame.height);
    }
    let natural_height = panel.data.panel[3] * panel.zoom;
    let natural_width = panel.data.panel[2] * panel.zoom;
    let frame = Frame {
        width: natural_width.min(frame.width),
        height: natural_height.min(frame.height),
        ..*frame
    };
    Some((frame, Content::Standings(Arc::new(panel))))
}

fn prepare_no_data(fields: &Fields, frame: Frame, settings: &Settings) -> (Frame, Content) {
    let presentation = match fields
        .get("headerChipStyle")
        .and_then(serde_json::Value::as_str)
    {
        Some("neutral") => HeaderPresentation::Neutral,
        Some("text") => HeaderPresentation::Text,
        _ => HeaderPresentation::Semantic,
    };
    let mut panel = empty_panel();
    panel.no_data = Some(NoData {
        driver_count: setting(fields, "showTotalDrivers", true),
        strength_of_field: setting(fields, "showSOF", true),
        session_time: setting(fields, "showSessionTime", true),
        icon_labels: fields
            .get("headerChipLabelMode")
            .and_then(serde_json::Value::as_str)
            == Some("icon"),
        header: presentation,
        font_scale: settings.font_scale,
    });
    panel.data.columns = None;
    panel.fit((frame.width / settings.width()).clamp(0.1, 4.));

    (frame, Content::Standings(Arc::new(panel)))
}

fn empty_panel() -> Panel {
    let mut left = 10.;
    let tracks = LABELS
        .into_iter()
        .zip(WIDTHS)
        .map(|(label, width)| {
            let track = Track {
                label: label.to_owned(),
                left,
                width,
            };
            left += width + 2.;
            track
        })
        .collect();
    Panel {
        live: true,
        no_data: None,
        data: Capture {
            panel: [0., 0., DESIGN_WIDTH, DESIGN_HEIGHT],
            grid: String::new(),
            header: None,
            columns: Some(Bar {
                bounds: [0., 0., DESIGN_WIDTH, 26.],
                text: String::new(),
            }),
            rows: Vec::new(),
            footer: Bar {
                bounds: [0.; 4],
                text: String::new(),
            },
        },
        tracks,
        frame: 0,
        zoom: 1.,
        scale: 1.,
    }
}

fn live_rows(panel: &mut Panel, settings: &Settings, field: &Table, height: f32) {
    panel.live = true;
    panel.data.header = None;
    let header_height = panel.data.columns.as_mut().map_or(0., |bar| {
        bar.bounds[1] = 0.;
        bar.bounds[3]
    });
    let row_limit = ((height / panel.zoom - header_height) / ROW_HEIGHT)
        .floor()
        .max(0.) as usize;
    let mut best = HashMap::<_, f32>::new();
    for row in &field.rows {
        if let Some(time) = row.live.best_lap_time {
            best.entry(row.car.car_class_id)
                .and_modify(|previous| *previous = previous.min(time))
                .or_insert(time);
        }
    }
    let position = |row: &mt_telemetry::native::Row| {
        if settings.live_positions {
            row.live.live_position
        } else {
            row.live.position
        }
    };
    let mut rows: Vec<_> = field
        .rows
        .iter()
        .filter(|row| row.live.is_player || !settings.hide_retired || !row.live.is_retired)
        .collect();
    rows.sort_by_key(|row| position(row));
    let width = panel.data.panel[2];
    panel.data.rows = rows
        .into_iter()
        .take(row_limit)
        .enumerate()
        .map(|(index, row)| {
            let live = &row.live;
            let cells = panel
                .tracks
                .iter()
                .map(|track| match track.label.as_str() {
                    "POS" => position(row).to_string(),
                    "#" => row.car.car_number.clone(),
                    "±" => live.start_pos_overall.map_or_else(missing, |start| {
                        format!("{:+}", start.saturating_sub(position(row)))
                    }),
                    "DRIVER" => row.car.user_name.clone(),
                    "SR" => row.car.lic_string.replace(' ', "\n"),
                    "IR" => row.car.i_rating.to_string(),
                    "±IR" => if settings.live_positions {
                        live.estimated_ir_delta_live
                    } else {
                        live.estimated_ir_delta_official
                    }
                    .map_or_else(missing, |value| format!("{value:+}")),
                    "LAPS" => live.lap.to_string(),
                    "LAST" => lap_time(live.last_lap_time),
                    "BEST" => lap_time(live.best_lap_time),
                    "BRAND" => row.car.car_screen_name_short.clone(),
                    "TIRE" => live.tire_compound.clone(),
                    _ => missing(),
                })
                .collect();
            Row {
                bounds: [
                    0.,
                    header_height + index as f32 * ROW_HEIGHT,
                    width,
                    ROW_HEIGHT,
                ],
                player: live.is_player,
                radio: false,
                class_color: row.car.car_class_color.trim_start_matches("0x").to_owned(),
                class_id: row.car.car_class_id as u32,
                class_best: live
                    .best_lap_time
                    .is_some_and(|time| best.get(&row.car.car_class_id) == Some(&time)),
                flag: None,
                cells,
            }
        })
        .collect();
    panel.data.panel[3] = header_height + panel.data.rows.len() as f32 * ROW_HEIGHT;
}

fn missing() -> String {
    "-".into()
}

fn lap_time(seconds: Option<f32>) -> String {
    seconds
        .filter(|value| value.is_finite() && *value > 0.)
        .map_or_else(missing, |value| {
            let millis = (value * 1000.).round() as u64;
            format!(
                "{}:{:02}.{:03}",
                millis / 60000,
                millis / 1000 % 60,
                millis % 1000
            )
        })
}

inventory::submit! {
    Manifest {
        kind: "standings",
        template,
        resolve_settings: resolve,
        demand,
        prepare,
    }
}

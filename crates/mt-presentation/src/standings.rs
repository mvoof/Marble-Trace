use anyhow::{ensure, Context as _, Result};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
pub struct Bar {
    #[serde(rename = "box")]
    pub bounds: [f32; 4],
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    #[serde(rename = "box")]
    pub bounds: [f32; 4],
    pub player: bool,
    pub radio: bool,
    pub class_color: String,
    pub class_id: u32,
    #[serde(default)]
    pub class_best: bool,
    pub flag: Option<String>,
    pub cells: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
pub struct Capture {
    pub panel: [f32; 4],
    pub grid: String,
    pub header: Option<Bar>,
    pub columns: Option<Bar>,
    pub rows: Vec<Row>,
    pub footer: Bar,
}

#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
pub struct Track {
    pub label: String,
    pub left: f32,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HeaderPresentation {
    Semantic,
    Neutral,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoData {
    pub driver_count: bool,
    pub strength_of_field: bool,
    pub session_time: bool,
    pub icon_labels: bool,
    pub header: HeaderPresentation,
    pub font_scale: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
pub struct Panel {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_data: Option<NoData>,
    pub data: Capture,
    pub tracks: Vec<Track>,
    pub frame: u8,
    pub zoom: f32,
    pub scale: f32,
}

fn lap_ms(value: &str) -> Option<u32> {
    let (minutes, rest) = value.split_once(':')?;
    let (seconds, millis) = rest.split_once('.')?;
    Some(
        minutes.parse::<u32>().ok()? * 60000
            + seconds.parse::<u32>().ok()? * 1000
            + millis.parse::<u32>().ok()?,
    )
}

impl Panel {
    pub fn fit(&mut self, zoom: f32) {
        self.scale = self.scale / self.zoom * zoom;
        self.zoom = zoom;
    }

    pub fn from_capture(json: &str, frame: u8, zoom: f32) -> Result<Self> {
        let mut data: Capture = serde_json::from_str(json)?;
        let scale = data.rows[0].bounds[3] / 25. * zoom;
        let mut labels: Vec<_> = data
            .columns
            .as_ref()
            .map_or("POS\n#\nDRIVER\nLAST\nBEST", |bar| bar.text.as_str())
            .lines()
            .collect();
        if data.rows[0].flag.is_some() {
            labels.insert(3, "FLAG");
        }
        let mut tracks = Vec::new();
        let mut left = 10.;
        for (label, width) in labels.into_iter().zip(data.grid.split_whitespace()) {
            let width = width.trim_end_matches("px").parse::<f32>()?;
            tracks.push(Track {
                label: label.into(),
                left,
                width,
            });
            left += width + 2.;
        }
        ensure!(
            data.rows.iter().all(|row| row.cells.len() == tracks.len()),
            "Unexpected grid"
        );
        // The reference is in overall order. Class honours still use the
        // fastest recorded lap in each class, independent of track position.
        let best = tracks
            .iter()
            .position(|track| track.label == "BEST")
            .ok_or_else(|| anyhow::anyhow!("Missing BEST"))?;
        let mut times = std::collections::HashMap::new();
        for row in &data.rows {
            if let Some(time) = lap_ms(&row.cells[best]) {
                let fastest = times.entry(row.class_id).or_insert(time);
                *fastest = (*fastest).min(time);
            }
        }
        for row in &mut data.rows {
            row.class_best = lap_ms(&row.cells[best])
                .is_some_and(|time| times.get(&row.class_id) == Some(&time));
        }
        Ok(Self {
            live: false,
            no_data: None,
            data,
            tracks,
            frame,
            zoom,
            scale,
        })
    }

    pub fn configure(
        &mut self,
        mut next: Self,
        headers: bool,
        hidden: &[bool],
        zoom: f32,
    ) -> Result<()> {
        next.fit(zoom);
        ensure!(
            hidden.len() == next.tracks.len(),
            "Unexpected Standings columns"
        );
        for (index, _) in hidden.iter().enumerate().rev().filter(|(_, hide)| **hide) {
            let removed = next.tracks.remove(index).width + 2.;
            next.data.panel[2] -= removed;
            for track in &mut next.tracks[index..] {
                track.left -= removed;
            }
            for row in &mut next.data.rows {
                row.cells.remove(index);
            }
        }
        if !headers {
            let height = next.data.columns.take().context("Missing headers")?.bounds[3];
            next.data.panel[3] -= height;
            next.data.footer.bounds[1] -= height;
            for row in &mut next.data.rows {
                row.bounds[1] -= height;
            }
        }
        *self = next;
        Ok(())
    }
}

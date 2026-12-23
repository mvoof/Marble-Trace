use super::*;

const COLUMNS: [(&str, &str); 16] = [
    ("showPosition", "common.showPosition"),
    ("showCarNumber", "standings.showCarNumber"),
    ("showPosChange", "standings.showPosChange"),
    ("showCountryFlag", "common.showCountryFlag"),
    ("showDriverName", "common.showDriverName"),
    ("showLicBadge", "common.showLicBadge"),
    ("showIRating", "common.showIRating"),
    ("showIrChange", "standings.showIrChange"),
    ("showLapsCompleted", "standings.showLapsCompleted"),
    ("showGap", "standings.showGap"),
    ("showInterval", "standings.showInterval"),
    ("showLastLap", "standings.showLastLap"),
    ("showLapDelta", "standings.showLapDelta"),
    ("showBestLap", "standings.showBestLap"),
    ("showBrand", "standings.showBrand"),
    ("showTire", "standings.showTire"),
];

impl Panel {
    fn standings_toggle(
        &self,
        widget: &Widget,
        (key, label): (&'static str, &str),
        description: Option<&str>,
        default: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let value = widget
            .settings
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(default);
        self.toggle(
            Toggle {
                id: key,
                title: self
                    .catalog
                    .text(&format!("widgets:settingsPanels.{label}")),
                description: description
                    .map(|text| self.catalog.text(&format!("widgets:settingsPanels.{text}"))),
                value,
                edit: WidgetEdit::Setting(key.into(), (!value).into()),
                compact: description.is_none(),
            },
            cx,
        )
    }

    pub(super) fn standings_groups(
        &mut self,
        widget: &Widget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Div; 3] {
        let header = self.standings_toggle(
            widget,
            ("showColumnHeaders", "standings.showColumnHeaders"),
            Some("standings.showColumnHeadersDesc"),
            true,
            cx,
        );
        let mut columns = div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .pt(px(16.))
            .mt(px(16.))
            .border_t_1()
            .border_color(rgba(SUNKEN_EDGE));
        for (key, label) in COLUMNS {
            columns = columns.child(self.standings_toggle(
                widget,
                (key, label),
                None,
                key != "showCountryFlag",
                cx,
            ));
        }
        let columns = self.group("columns", div().child(header).child(columns), cx);

        let retired = self.standings_toggle(
            widget,
            ("hideRetiredDrivers", "standings.hideRetiredDrivers"),
            Some("standings.hideRetiredDriversDesc"),
            false,
            cx,
        );
        let live = self.standings_toggle(
            widget,
            ("useLivePositions", "common.useLivePositions"),
            Some("standings.useLivePositionsDesc"),
            true,
            cx,
        );
        let content = self.group(
            "content",
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(retired)
                .child(live),
            cx,
        );

        let width_label = self
            .catalog
            .text("widgets:settingsPanels.common.nameColumnWidth");
        let width = widget
            .settings
            .get("nameColumnWidth")
            .and_then(Value::as_f64)
            .unwrap_or(200.) as f32;
        let slider = self.slider(
            SliderEdit::Number("nameColumnWidth"),
            width_label.clone(),
            width,
            (100., 400., 5.),
            window,
            cx,
        );
        let display = self.group(
            "display",
            div().child(field_label(width_label)).child(slider),
            cx,
        );
        [columns, content, display]
    }
}

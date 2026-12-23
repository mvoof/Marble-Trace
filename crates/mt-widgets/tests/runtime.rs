use mt_app::{
    profile::Settings,
    screens::{PanelTarget, ScreenId, Screens, WidgetEdit},
};
use mt_computations::ProcessorId;
use mt_design::{Catalog, Language};
use mt_presentation::{standings::Panel, Content, Item};
use mt_telemetry::native::{Demand, View};
use mt_widgets::{
    parse_widget_color, widget_color_with_opacity, Input, RegistrationError, Registry,
};
use serde_json::json;
use std::{sync::Arc, time::Instant};

fn setup() -> anyhow::Result<(Registry, Screens, ScreenId, Content)> {
    let registry = Registry::built_in().map_err(|error| anyhow::anyhow!("{error:?}"))?;
    let settings = Settings::checked(json!({
        "app": {}, "units": {"system": "metric"}, "widgetTemplates": {}, "activeLayoutId": "race",
        "layouts": [{"id": "race", "name": "", "createdAt": 1, "monitors": [{
            "name": "DISPLAY1", "bounds": {"x": -1600, "y": 120, "width": 1600, "height": 900},
            "pages": [{"id":"first", "name":""}, {"id":"second", "name":""}],
            "widgets": [
                {"id": "large", "type": "standings", "enabled": true, "pageId": "first",
                    "frame": {"x": 20, "y": 80, "width": 900, "height": 500, "z": 2},
                    "settings": {"opacity": 0.6, "backgroundColor": "transparent"}},
                {"id": "small", "type": "standings", "enabled": true, "pageId": "first",
                    "frame": {"x": 40, "y": 500, "width": 450, "height": 300, "z": 1},
                    "settings": {"showColumnHeaders": false, "showBrand": false, "nameColumnWidth": 130}},
                {"id": "saved-new-type", "type": "unsupported", "enabled": true, "pageId": "first",
                    "frame": {"x": 1, "y": 1, "width": 300, "height": 300}, "settings": {}},
                {"id": "alternate", "type": "standings", "enabled": true, "pageId": "second",
                    "frame": {"x": 90, "y": 70, "width": 600, "height": 350}, "settings": {}}
            ]
        }]}]
    }))?;
    let mut screens = Screens::load(&settings).map_err(|error| anyhow::anyhow!("{error:?}"))?;
    registry.register(&mut screens);
    let frame = Panel::from_capture(
        include_str!("../../../apps/desktop/assets/standings/default.json"),
        0,
        1.,
    )?;
    Ok((
        registry,
        screens,
        ScreenId::new("race", "DISPLAY1"),
        Content::Standings(Arc::new(frame)),
    ))
}

#[test]
fn settings_page_and_hide_all_are_independent() {
    let (registry, mut screens, id, preview) = setup().unwrap();
    let now = Instant::now();
    let catalog = Catalog::new(Language::En);
    let initial = registry.project(&screens, &id, now, false);
    assert!(initial
        .demand()
        .products
        .contains(ProcessorId::DriverEntries));
    let waiting = initial.prepare(Input::Live(&View::default()), &catalog);
    assert_eq!(waiting.len(), 2);
    for item in waiting {
        let Content::Standings(panel) = item.content;
        assert!(panel.data.rows.is_empty());
        assert!(panel.no_data.is_some());
    }
    let first = initial.prepare(Input::Preview(&preview), &catalog);
    assert_eq!(
        first
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["small", "large"]
    );
    let Content::Standings(small) = &first[0].content;
    let Content::Standings(large) = &first[1].content;
    assert!(small.data.columns.is_none());
    assert!(large.data.columns.is_some());
    assert_eq!(first[1].appearance.opacity, 0.6);
    assert_eq!(first[1].appearance.background, Some(0));
    assert_eq!((first[1].frame.left, first[1].frame.top), (20., 80.));
    assert!(small.tracks.iter().all(|track| track.label != "BRAND"));
    assert!(large.tracks.iter().any(|track| track.label == "BRAND"));
    let wire = serde_json::to_string(&first).unwrap();
    assert_eq!(serde_json::from_str::<Vec<Item>>(&wire).unwrap(), first);

    screens.select(&id, "second").unwrap();
    let second = registry
        .project(&screens, &id, now, false)
        .prepare(Input::Preview(&preview), &catalog);
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].id, "alternate");
    let hidden = registry.project(&screens, &id, now, true);
    assert_eq!(hidden.demand(), Demand::default());
    assert!(hidden
        .prepare(Input::Preview(&preview), &catalog)
        .is_empty());

    screens.select(&id, "first").unwrap();
    let restored = registry
        .project(&screens, &id, now, false)
        .prepare(Input::Preview(&preview), &catalog);
    assert_eq!(restored, first);
    screens.reset_settings(&id, "small").unwrap();
    let reset = registry
        .project(&screens, &id, now, false)
        .prepare(Input::Preview(&preview), &catalog);
    assert!(reset[0].frame.width > restored[0].frame.width);
    assert_eq!(reset[1], restored[1]);
}

#[test]
fn registry_rejects_duplicate_types() {
    let manifest = inventory::iter::<mt_widgets::Manifest>
        .into_iter()
        .find(|manifest| manifest.kind == "standings")
        .unwrap();
    assert!(matches!(
        Registry::new([manifest, manifest]),
        Err(RegistrationError::Duplicate("standings"))
    ));
}

#[test]
fn fresh_catalog_uses_the_registered_template_and_tracks_only_actual_edits() {
    let settings = Settings::checked(json!({
        "app": {}, "units": {"system": "metric"}, "widgetTemplates": {},
        "activeLayoutId": null, "layouts": []
    }))
    .unwrap();
    let mut screens = Screens::load(&settings).unwrap();
    let registry = Registry::built_in().unwrap();
    registry.register(&mut screens);
    let kind = registry
        .manifests()
        .find(|manifest| manifest.kind == "standings")
        .unwrap()
        .kind;
    let target = PanelTarget::Template(kind.into());
    assert!(screens.panel_widget(&target).unwrap().frame.width > 0.);
    assert_eq!(
        screens.settings(&settings).unwrap().value(),
        settings.value()
    );
    screens
        .edit_widget(
            &target,
            WidgetEdit::Setting("backgroundColor".into(), json!("#a9582f80")),
        )
        .unwrap();
    let profile = screens.settings(&settings).unwrap();
    let restored = Screens::load(&profile)
        .unwrap()
        .panel_widget(&target)
        .unwrap();
    assert_eq!(restored.settings["backgroundColor"], "#a9582f80");
    assert_eq!(
        mt_widgets::parse_widget_color("rgb(11,12,14)"),
        Some(0x0b0c0eff)
    );
    assert_eq!(
        mt_widgets::parse_widget_color("#a9582f80"),
        Some(0xa9582f80)
    );
}

#[test]
fn opacity_edits_keep_both_rgb_colors_across_hide_reload_and_reset() {
    let (_, mut screens, screen, _) = setup().unwrap();
    let target = |widget: &str| PanelTarget::Instance {
        layout: screen.layout.clone(),
        widget: widget.into(),
    };
    let original = target("large");
    let template = PanelTarget::Template("standings".into());
    let colors = [
        ("backgroundColor", "rgb(11,12,14)"),
        ("borderColor", "#ab12cd6f"),
    ];
    for (key, value) in colors {
        screens
            .edit_widget(&original, WidgetEdit::Setting(key.into(), json!(value)))
            .unwrap();
    }

    let copy_id = screens.duplicate(&screen, "large").unwrap();
    let copy = target(&copy_id);
    for (key, value) in colors {
        let rgba = parse_widget_color(value).unwrap();
        let edited = widget_color_with_opacity(rgba, 0);
        assert_eq!(parse_widget_color(&edited).unwrap(), rgba & 0xffffff00);
        screens
            .edit_widget(&copy, WidgetEdit::Setting(key.into(), json!(edited)))
            .unwrap();
    }

    screens.disable(&screen, "first", "standings").unwrap();
    let settings = Settings::checked(json!({
        "app": {}, "units": {"system": "metric"}, "widgetTemplates": {}, "activeLayoutId": null, "layouts": []
    })).unwrap();
    let persisted = screens.settings(&settings).unwrap();
    let mut screens = Screens::load(&persisted).unwrap();
    Registry::built_in().unwrap().register(&mut screens);
    for (key, value) in colors {
        let original_color = parse_widget_color(value).unwrap();
        let saved = screens.panel_widget(&copy).unwrap();
        assert!(!saved.enabled);
        let saved_color = parse_widget_color(saved.settings[key].as_str().unwrap()).unwrap();
        assert_eq!(saved_color, original_color & 0xffffff00);
        let restored = widget_color_with_opacity(saved_color, 100);
        screens
            .edit_widget(&copy, WidgetEdit::Setting(key.into(), json!(restored)))
            .unwrap();
        let edited = screens.panel_widget(&copy).unwrap();
        assert_eq!(
            parse_widget_color(edited.settings[key].as_str().unwrap()),
            Some(original_color | 0xff)
        );
        assert_eq!(
            screens.panel_widget(&original).unwrap().settings[key],
            value
        );
        assert!(screens
            .panel_widget(&template)
            .unwrap()
            .settings
            .get(key)
            .is_none());
    }
    screens.edit_widget(&copy, WidgetEdit::Reset).unwrap();
    assert!(screens.panel_widget(&copy).unwrap().settings.is_empty());
}

#[test]
fn live_field_replaces_missing_data_and_keeps_real_cell_values() {
    use mt_telemetry::native::{Results, Row, Snapshot, Table};

    let (registry, screens, id, _) = setup().unwrap();
    let now = Instant::now();
    let catalog = Catalog::new(Language::En);
    let projection = registry.project(&screens, &id, now, false);
    let absent = View::default();
    let waiting = projection.prepare(Input::Live(&absent), &catalog);
    assert_eq!(waiting.len(), 2);
    for item in &waiting {
        let Content::Standings(panel) = &item.content;
        assert!(panel.no_data.is_some());
        assert!(panel.data.rows.is_empty());
    }

    let row = Row {
        entry: None,
        car: Arc::new(mt_model::sim::session::CarEntry {
            user_name: "Telemetry Driver".into(),
            car_number: "84".into(),
            ..Default::default()
        }),
        live: serde_json::from_value(json!({
            "carIdx": 8, "tireCompound": "Dry", "position": 3, "classPosition": 3,
            "livePosition": 2, "liveClassPosition": 2, "lap": 5, "startPosOverall": 4,
            "lastLapTime": 75.123, "bestLapTime": 74.982, "f2Time": 0.0, "estTime": 0.0,
            "trackSurface": "OnTrack", "isPlayer": true, "onPitRoad": false,
            "estimatedIrDeltaLive": 12, "estimatedIrDeltaOfficial": -8,
            "classEstLapTime": 75.0, "rawFlags": 0,
            "isRetired": false, "isFinished": false, "isTowed": false, "pitState": "none"
        }))
        .unwrap(),
    };
    let view = View {
        computed: Some(Snapshot(Arc::new(Results {
            field: Some(Arc::new(Table {
                rows: vec![row],
                ..Default::default()
            })),
            ..Default::default()
        }))),
        ..Default::default()
    };
    let items = projection.prepare(Input::Live(&view), &catalog);
    assert_eq!(items.len(), 2);
    let Content::Standings(table) = &items[1].content;
    assert!(table.live);
    assert!(table.no_data.is_none());
    for (column, expected) in [
        ("POS", "2"),
        ("DRIVER", "Telemetry Driver"),
        ("±IR", "+12"),
        ("LAST", "1:15.123"),
    ] {
        let index = table
            .tracks
            .iter()
            .position(|track| track.label == column)
            .unwrap();
        assert_eq!(table.data.rows[0].cells[index], expected);
    }
    assert_eq!(projection.prepare(Input::Live(&absent), &catalog), waiting);
    assert_eq!(projection.prepare(Input::Live(&view), &catalog), items);
}

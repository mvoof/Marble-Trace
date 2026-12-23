use mt_app::{
    profile::{Profile, Settings},
    screens::*,
};
use serde_json::json;
use std::time::{Duration, Instant};

fn fixture() -> std::io::Result<Settings> {
    let remote = json!({
        "name":"pad", "kind":"remote", "slug":"dash", "background":"#123456",
        "bounds":{"x":2000,"y":0,"width":500,"height":300},
        "pages":[{"id":"first","name":""},{"id":"b","name":"B"},{"id":"c","name":"C"}],
        "widgets":[]
    });
    let display = json!({
        "name":"left", "bounds":{"x":-500,"y":0,"width":500,"height":300}, "widgets":[]
    });
    Settings::checked(json!({
        "app":{}, "units":{"system":"metric"},
        "widgetTemplates":{"fuel":{
            "enabled":false, "size":{"width":120,"height":60}, "settings":{"color":"red"}
        }},
        "activeLayoutId":"race",
        "layouts":[
            {"id":"pit","name":"Pit","createdAt":1,"monitors":[remote]},
            {"id":"race","name":"Race","createdAt":2,"monitors":[display,remote]}
        ]
    }))
}

#[test]
fn holds_are_temporary_and_cycle_from_the_visible_page() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let pad = ScreenId::new("race", "pad");
    assert_eq!(screens.remote("dash"), Some(pad.clone()));
    screens.edit("pit").unwrap();
    screens.press(&pad, "b", "wheel", "one", start).unwrap();
    screens.press(&pad, "c", "keys", "two", at(10)).unwrap();
    assert_eq!(screens.visible(&pad, at(249)), Some("first"));
    assert_eq!(screens.visible(&pad, at(250)), Some("b"));
    assert_eq!(screens.visible(&pad, at(260)), Some("c"));
    screens.cycle(&pad, Direction::Previous, at(260)).unwrap();
    screens.release("wheel", "one");
    assert_eq!(screens.visible(&pad, at(261)), Some("c"));
    screens.disconnect("keys");
    assert_eq!(screens.visible(&pad, at(262)), Some("b"));
    screens
        .press(&pad, "first", "keys", "three", at(270))
        .unwrap();
    screens.activate("pit").unwrap();
    assert_eq!(screens.remote("dash"), Some(ScreenId::new("pit", "pad")));
    screens.activate("race").unwrap();
    assert_eq!(screens.editor(), Some("pit"));
    assert_eq!(screens.visible(&pad, at(600)), Some("b"));
}

#[test]
fn legacy_profile_preserves_ownership_on_reorder_and_deletion() {
    let root = tempfile::tempdir().unwrap();
    let mut legacy = fixture().unwrap().value().clone();
    legacy["schemaVersion"] = json!(9);
    let pad = &mut legacy["layouts"][1]["monitors"][1];
    pad["startPageId"] = json!("c");
    pad["widgets"] = json!([{"id":"fuel","type":"fuel","enabled":true,"frame":{"x":2,"y":0,"width":120,"height":60},"settings":{"unknown":[1,2]},"future":true}]);
    let bytes = serde_json::to_vec(&json!({"settings":legacy})).unwrap();
    let path = root.path().join("settings.json");
    std::fs::write(&path, &bytes).unwrap();
    let mut profile = Profile::open(root.path()).unwrap();
    let mut screens = Screens::load(profile.settings().unwrap()).unwrap();
    let pad = ScreenId::new("race", "pad");
    let now = Instant::now();
    assert_eq!(screens.visible(&pad, now), Some("c"));
    assert_eq!(screens.paging_target().unwrap(), pad);
    screens.move_page(&pad, "first", 1).unwrap();
    screens.press(&pad, "first", "wheel", "one", now).unwrap();
    screens.press(&pad, "b", "wheel", "two", now).unwrap();
    screens.release("wheel", "two");
    assert_eq!(
        screens.projection(&pad, now + HOLD_DELAY).unwrap()[0].id,
        "fuel"
    );
    screens.delete_page(&pad, "first").unwrap();
    assert!(screens.screen(&pad).unwrap().widgets.is_empty());
    assert_eq!(screens.visible(&pad, now + HOLD_DELAY), Some("c"));
    screens.delete_page(&pad, "c").unwrap();
    assert_eq!(screens.delete_page(&pad, "b"), Err(Error::LastPage));
    assert_eq!(screens.paging_target(), Err(Error::NoPagingTarget));
    screens.add_page(&pad, "new").unwrap();
    screens.press(&pad, "b", "wheel", "one", now).unwrap();
    profile
        .update(screens.settings(profile.settings().unwrap()).unwrap())
        .unwrap();
    profile.close().unwrap();
    let profile = Profile::open(root.path()).unwrap();
    let restored = Screens::load(profile.settings().unwrap()).unwrap();
    assert_eq!(restored.visible(&pad, now + HOLD_DELAY), Some("new"));
    assert_eq!(
        restored.screen(&pad).unwrap().extra["background"],
        "#123456"
    );
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    profile.close().unwrap();
}

#[test]
fn copies_are_independent_and_groups_are_page_local() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let pad = ScreenId::new("race", "pad");
    let left = ScreenId::new("race", "left");
    let first = screens.enable(&pad, "first", "fuel").unwrap();
    assert_eq!(screens.enable(&pad, "first", "fuel").unwrap(), first);
    let copy = screens.duplicate(&pad, &first).unwrap();
    assert_eq!(copy, "fuel-2");
    let widgets = &screens.screen(&pad).unwrap().widgets;
    assert_eq!(widgets[1].frame.x, 214.);
    assert_eq!(widgets[1].frame.y, 144.);
    assert_eq!(screens.ordinal(&pad, &copy), Some((2, 2)));
    screens.reset_settings(&pad, &copy).unwrap();
    assert_eq!(
        screens.screen(&pad).unwrap().widgets[0].settings["color"],
        "red"
    );
    screens.transfer(&pad, &copy, &left, "first").unwrap();
    screens.disable(&left, "first", "fuel").unwrap();
    screens.copy_settings(&pad, &first, &copy).unwrap();
    assert!(screens.screen(&pad).unwrap().widgets[0].settings.is_empty());
    assert_eq!(screens.remove_copy(&left, &copy), Err(Error::Original));
    let other = screens.enable(&pad, "b", "fuel").unwrap();
    assert_eq!(other, "fuel-3");
    let added = screens.add_widget(&pad, "first", "fuel").unwrap();
    assert_eq!(screens.ordinal(&pad, &added), Some((2, 2)));
    assert_eq!(screens.remove_type(&pad, "first", "fuel").unwrap(), 1);
    assert_eq!(screens.enable(&pad, "first", "fuel").unwrap(), first);
    let widgets = &screens.screen(&pad).unwrap().widgets;
    assert_eq!(widgets.len(), 2);
    assert!(widgets[0].settings.is_empty());
    assert_eq!(widgets[1].settings["color"], "red");
}

#[test]
fn clone_is_independent_and_address_falls_back_in_layout_order() {
    let mut value = fixture().unwrap().value().clone();
    value["layouts"][1]["monitors"][1]["backgroundImage"] = json!("pad.png");
    let mut screens = Screens::load(&Settings::checked(value).unwrap()).unwrap();
    screens.edit("pit").unwrap();
    let skipped = screens
        .clone_layout("race", "copy", 400, |_, _| None)
        .unwrap();
    assert_eq!(skipped, ["pad"]);
    assert_eq!(screens.active().unwrap().id, "race");
    assert_eq!(screens.editor(), Some("pit"));
    let pad = ScreenId::new("copy", "pad");
    assert_eq!(screens.layout("copy").unwrap().name, "Race (Copy)");
    assert!(!screens
        .screen(&pad)
        .unwrap()
        .extra
        .contains_key("backgroundImage"));
    screens.select(&pad, "b").unwrap();
    screens.activate("copy").unwrap();
    assert_eq!(screens.remote("dash"), Some(pad.clone()));
    screens.remove_screen(&pad).unwrap();
    assert_eq!(screens.remote("dash"), Some(ScreenId::new("pit", "pad")));
    screens.activate("race").unwrap();
    assert_eq!(
        screens.visible(&ScreenId::new("race", "pad"), Instant::now()),
        Some("first")
    );
}

#[test]
fn legacy_start_is_consumed_once_and_cannot_reappear_after_deletion() {
    let mut value = fixture().unwrap().value().clone();
    value["layouts"][1]["monitors"][1]["startPageId"] = json!("c");
    let mut screens = Screens::load(&Settings::checked(value).unwrap()).unwrap();
    let pad = ScreenId::new("race", "pad");
    screens.select(&pad, "b").unwrap();
    screens.delete_page(&pad, "b").unwrap();
    assert_eq!(screens.visible(&pad, Instant::now()), Some("first"));
}

#[test]
fn releasing_the_newest_hold_restores_the_older_one_and_unbinding_cancels_pending() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let pad = ScreenId::new("race", "pad");
    let now = Instant::now();
    screens.press(&pad, "b", "wheel", "one", now).unwrap();
    screens.press(&pad, "c", "wheel", "two", now).unwrap();
    assert_eq!(screens.visible(&pad, now + HOLD_DELAY), Some("c"));
    screens.release("wheel", "two");
    assert_eq!(screens.visible(&pad, now + HOLD_DELAY), Some("b"));
    screens
        .press(&pad, "c", "wheel", "two", now + HOLD_DELAY)
        .unwrap();
    screens.unbind("two");
    assert_eq!(screens.visible(&pad, now + HOLD_DELAY * 2), Some("b"));
    screens.activate("pit").unwrap();
    screens.activate("race").unwrap();
    assert_eq!(screens.visible(&pad, now + HOLD_DELAY * 2), Some("first"));
}

#[test]
fn shipped_templates_fill_gaps_and_manifest_resolves_reset_geometry() {
    use mt_app::profile::schema::Size;
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let pad = ScreenId::new("race", "pad");
    let template = || {
        serde_json::from_value(json!({
            "size":{"width":90,"height":40}, "enabled":false, "settings":{}
        }))
    };
    screens.register_type("fuel", template().unwrap(), |_, _| None);
    screens.register_type("timer", template().unwrap(), |_, _| {
        Some(Size {
            width: 80.,
            height: 40.,
            extra: Default::default(),
        })
    });
    let timer = screens.enable(&pad, "first", "timer").unwrap();
    screens.enable(&pad, "first", "fuel").unwrap();
    let copy = screens.add_widget(&pad, "first", "timer").unwrap();
    let widgets = &screens.screen(&pad).unwrap().widgets;
    assert_eq!(widgets[0].frame.width, 90.);
    assert_eq!(widgets[1].id, copy);
    assert_eq!(widgets[2].settings["color"], "red");
    screens.reset_settings(&pad, &timer).unwrap();
    assert_eq!(screens.screen(&pad).unwrap().widgets[0].frame.width, 80.);
}

#[test]
fn widget_panel_targets_round_trip_without_crossing_instances_or_templates() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path()).unwrap();
    let mut value = fixture().unwrap().value().clone();
    value["widgetTemplates"]["fuel"]["future"] = json!(["keep"]);
    let settings = Settings::checked(value).unwrap();
    let mut screens = Screens::load(&settings).unwrap();
    let screen = ScreenId::new("race", "left");
    let template = PanelTarget::Template("fuel".into());
    let original = screens.enable(&screen, "first", "fuel").unwrap();
    let copy = screens.duplicate(&screen, &original).unwrap();
    let instance = |widget: &str| PanelTarget::Instance {
        layout: "race".into(),
        widget: widget.into(),
    };
    let original = instance(&original);
    let copy = instance(&copy);
    let setting = |value| WidgetEdit::Setting("color".into(), json!(value));
    screens.edit_widget(&template, setting("green")).unwrap();
    screens
        .edit_widget(&template, WidgetEdit::Layer(99.))
        .unwrap();
    assert_eq!(screens.panel_widget(&template).unwrap().frame.z, Some(99.));
    screens.edit_widget(&copy, setting("blue")).unwrap();
    screens
        .edit_widget(&copy, WidgetEdit::Hotkeys(false))
        .unwrap();
    screens.edit_widget(&copy, WidgetEdit::Layer(42.)).unwrap();
    screens
        .edit_widget(&original, WidgetEdit::Layer(13.))
        .unwrap();

    screens.disable(&screen, "first", "fuel").unwrap();
    assert!(!screens.panel_widget(&original).unwrap().enabled);
    assert!(!screens.panel_widget(&copy).unwrap().enabled);
    screens.enable(&screen, "first", "fuel").unwrap();

    profile
        .update(screens.settings(&settings).unwrap())
        .unwrap();
    profile.close().unwrap();
    let profile = Profile::open(directory.path()).unwrap();
    let settings = profile.settings().unwrap();
    let mut screens = Screens::load(settings).unwrap();
    assert_eq!(
        settings.value()["widgetTemplates"]["fuel"]["future"],
        json!(["keep"])
    );
    assert_eq!(
        screens.panel_widget(&template).unwrap().settings["color"],
        "green"
    );
    assert_eq!(screens.panel_widget(&template).unwrap().frame.z, None);
    assert!(settings.value()["widgetTemplates"]["fuel"]["settings"]
        .get("zIndex")
        .is_none());
    let original = screens.panel_widget(&original).unwrap();
    assert!(original.enabled);
    assert_eq!(original.settings["color"], "red");
    assert_eq!(original.frame.z, Some(13.));
    let duplicate = screens.panel_widget(&copy).unwrap();
    assert!(!duplicate.enabled);
    assert_eq!(duplicate.hotkeys, Some(false));
    assert_eq!(duplicate.settings["color"], "blue");
    assert_eq!(duplicate.frame.z, Some(42.));
    screens.edit_widget(&copy, WidgetEdit::Reset).unwrap();
    let duplicate = screens.panel_widget(&copy).unwrap();
    assert!(duplicate.settings.is_empty());
    assert_eq!(duplicate.hotkeys, Some(false));
    assert_eq!(duplicate.frame.z, Some(42.));
}

#[test]
fn editor_viewport_fit_keeps_logical_drag_stable_at_two_window_dpis() {
    let area = Geometry {
        origin: Position { x: -1280., y: 120. },
        width: 4720.,
        height: 1440.,
    };
    let frame = Geometry {
        origin: Position { x: 83., y: 97. },
        width: 120.,
        height: 60.,
    };
    for (width, height, dpi) in [(980., 600., 1.), (480., 420., 1.5)] {
        let fit = Viewport::fit(
            area,
            Geometry {
                origin: Position { x: 65., y: 80. },
                width,
                height,
            },
        )
        .unwrap();
        let pointer = fit
            .project(Geometry {
                origin: Position { x: -900., y: 270. },
                ..frame
            })
            .origin;
        let screen_start = Position {
            x: pointer.x * dpi,
            y: pointer.y * dpi,
        };
        let screen_end = Position {
            x: screen_start.x + 113. * fit.scale * dpi,
            y: screen_start.y - 28. * fit.scale * dpi,
        };
        let start = fit.world(Position {
            x: screen_start.x / dpi,
            y: screen_start.y / dpi,
        });
        let end = fit.world(Position {
            x: screen_end.x / dpi,
            y: screen_end.y / dpi,
        });
        assert_eq!(
            frame
                .move_by(
                    Position {
                        x: end.x - start.x,
                        y: end.y - start.y
                    },
                    None,
                    None
                )
                .origin,
            Position { x: 196., y: 69. }
        );
    }
}

#[test]
fn editor_resize_keeps_the_fixed_edge_and_snaps_the_moving_edge() {
    let frame = Geometry {
        origin: Position { x: 45., y: 54. },
        width: 150.,
        height: 80.,
    };
    let input = Resize {
        start: frame,
        drawn: frame,
        design: frame,
        handle: Handle {
            horizontal: Edge::Start,
            vertical: Edge::Start,
        },
        rule: ResizeRule::Free,
        pitch: Some(20.),
    };
    let snapped = input.apply(Position { x: 28., y: 14. }, false);
    assert_eq!(
        snapped,
        Geometry {
            origin: Position { x: 80., y: 60. },
            width: 115.,
            height: 74.
        }
    );
    let ratio = input.apply(Position { x: 28., y: 14. }, true);
    assert_eq!(ratio.height, 61.);
    assert_eq!(ratio.origin.y + ratio.height, 134.);
    let minimum = input.apply(Position { x: 400., y: 400. }, false);
    assert_eq!(
        minimum,
        Geometry {
            origin: Position { x: 160., y: 100. },
            width: 35.,
            height: 34.
        }
    );
    assert_eq!(ResizeRule::for_widget("crew-radio").handles().count(), 4);
    assert_eq!(ResizeRule::for_widget("timer").handles().count(), 2);
    assert_eq!(ResizeRule::for_widget("input-trace").handles().count(), 6);
    assert_eq!(ResizeRule::for_widget("standings").handles().count(), 8);
}

#[test]
fn editor_commands_merge_fields_and_stale_gestures_cannot_retarget() {
    let settings = fixture().unwrap();
    let mut screens = Screens::load(&settings).unwrap();
    let edited = ScreenId::new("pit", "pad");
    let active = ScreenId::new("race", "pad");
    let key = screens.enable(&edited, "first", "fuel").unwrap();
    assert_eq!(screens.enable(&active, "first", "fuel").unwrap(), key);
    screens.edit("pit").unwrap();
    let target = InstanceId {
        screen: edited.clone(),
        page: "first".into(),
        widget: key.clone(),
    };
    let live_panel = PanelTarget::Instance {
        layout: active.layout.clone(),
        widget: key.clone(),
    };
    let edited_panel = PanelTarget::Instance {
        layout: edited.layout.clone(),
        widget: key.clone(),
    };
    let live_frame = Geometry::from(&screens.panel_widget(&live_panel).unwrap().frame);
    let initial = Geometry::from(&screens.editor_instance(&target).unwrap().frame);
    let frame = Geometry {
        origin: Position { x: 45., y: 85. },
        ..initial
    };
    let token = screens
        .begin_geometry(GestureSource::Layouts, target.clone())
        .unwrap();
    let active_target = InstanceId {
        screen: active,
        page: "first".into(),
        widget: key,
    };
    let overlay_gesture = screens
        .begin_geometry(GestureSource::Overlay, active_target)
        .unwrap();
    assert_eq!(
        screens.begin_geometry(GestureSource::Layouts, target.clone()),
        Err(Error::Inactive)
    );
    assert_eq!(
        screens.place_instance(&target, initial),
        Err(Error::Inactive)
    );
    screens
        .edit_widget(
            &live_panel,
            WidgetEdit::Setting("color".into(), json!("blue")),
        )
        .unwrap();
    screens
        .edit_widget(&edited_panel, WidgetEdit::Layer(5.))
        .unwrap();
    screens.update_geometry(token, frame).unwrap();
    screens
        .edit_widget(&edited_panel, WidgetEdit::Hotkeys(false))
        .unwrap();
    screens.select(&edited, "b").unwrap();
    screens.select(&edited, "first").unwrap();
    assert_eq!(screens.update_geometry(token, initial), Err(Error::Missing));
    screens
        .update_geometry(overlay_gesture, live_frame)
        .unwrap();
    screens.close_editor();
    screens
        .update_geometry(overlay_gesture, live_frame)
        .unwrap();
    screens.end_geometry(overlay_gesture);
    screens.edit("pit").unwrap();
    assert_eq!(
        Geometry::from(&screens.panel_widget(&live_panel).unwrap().frame),
        live_frame
    );
    assert_eq!(
        screens.panel_widget(&live_panel).unwrap().settings["color"],
        "blue"
    );
    assert_eq!(
        screens.panel_widget(&edited_panel).unwrap().frame.z,
        Some(5.)
    );
    assert_eq!(
        screens.panel_widget(&edited_panel).unwrap().hotkeys,
        Some(false)
    );

    let root = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(root.path()).unwrap();
    screens
        .set_editor_grid(EditorGrid {
            shown: true,
            snap: false,
            step: 15,
        })
        .unwrap();
    profile
        .update(screens.settings(&settings).unwrap())
        .unwrap();
    profile.close().unwrap();
    let restored = Profile::open(root.path()).unwrap();
    let restored = Screens::load(restored.settings().unwrap()).unwrap();
    assert_eq!(
        Geometry::from(&restored.panel_widget(&edited_panel).unwrap().frame),
        frame
    );
    assert_eq!(
        restored.editor_grid(),
        EditorGrid {
            shown: true,
            snap: false,
            step: 15
        }
    );

    let token = screens
        .begin_geometry(GestureSource::Layouts, target.clone())
        .unwrap();
    screens.remove_screen(&edited).unwrap();
    assert_eq!(screens.update_geometry(token, initial), Err(Error::Missing));
    assert_eq!(
        Geometry::from(&screens.panel_widget(&live_panel).unwrap().frame),
        live_frame
    );
}

#[test]
fn remote_geometry_moves_with_its_local_widget_coordinates() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let remote = ScreenId::new("race", "pad");
    let fixed = ScreenId::new("race", "left");
    let key = screens.enable(&remote, "first", "fuel").unwrap();
    let instance = InstanceId {
        screen: remote.clone(),
        page: "first".into(),
        widget: key,
    };
    let frame = Geometry::from(&screens.editor_instance(&instance).unwrap().frame);
    let proposed = Geometry {
        origin: Position { x: -420., y: 50. },
        width: 500.,
        height: 300.,
    };
    screens.edit("race").unwrap();
    let token = screens.begin_screen_move(remote.clone()).unwrap();
    screens.finish_screen_move(token, Some(proposed)).unwrap();
    assert_eq!(screens.screen(&remote).unwrap().bounds.y, 300.);
    assert_eq!(
        Geometry::from(&screens.editor_instance(&instance).unwrap().frame),
        frame
    );
    assert_eq!(
        screens.move_remote_screen(&fixed, proposed),
        Err(Error::Missing)
    );
    let token = screens.begin_screen_move(remote.clone()).unwrap();
    screens.remove_screen(&remote).unwrap();
    screens.add_physical_screen(&remote, proposed).unwrap();
    assert_eq!(
        screens.finish_screen_move(token, Some(proposed)),
        Err(Error::Missing)
    );
}

#[test]
fn new_layout_starts_empty_on_primary_and_keeps_the_live_layout() {
    let current = fixture().unwrap();
    let no_layouts = Settings::checked(json!({
        "app": {}, "units": {"system":"metric"}, "widgetTemplates": {},
        "activeLayoutId": null, "layouts": []
    }))
    .unwrap();
    let mut screens = Screens::load(&no_layouts).unwrap();
    let bounds = Geometry {
        origin: Position { x: -1280., y: 120. },
        width: 1280.,
        height: 720.,
    };
    assert_eq!(
        screens.create_layout("created", "   ", 1700, Some(("left", bounds))),
        Err(Error::InvalidProfile)
    );
    screens
        .create_layout("created", "  My Layout  ", 1700, Some(("left", bounds)))
        .unwrap();
    assert_eq!(screens.active().map(|layout| layout.id.as_str()), None);
    assert_eq!(screens.editor(), None);
    let primary = ScreenId::new("created", "left");
    assert_eq!(screens.editor_page(&primary), Some("first"));
    let monitor = screens.screen(&primary).unwrap();
    assert!(monitor.widgets.is_empty());
    assert_eq!(Geometry::from(&monitor.bounds), bounds);
    let stored = screens.settings(&no_layouts).unwrap();
    let restored = Screens::load(&stored).unwrap();
    assert_eq!(restored.layout("created").unwrap().name, "My Layout");
    assert_eq!(
        restored.layout("created").unwrap().created_at.as_u64(),
        Some(1700)
    );

    let mut screens = Screens::load(&current).unwrap();
    screens.create_layout("spare", "Spare", 1800, None).unwrap();
    assert_eq!(
        screens.active().map(|layout| layout.id.as_str()),
        Some("race")
    );
    assert!(screens.layout("spare").unwrap().monitors.is_empty());
}

#[test]
fn layout_exchange_preserves_missing_displays_and_rejects_broken_links() {
    let settings = fixture().unwrap();
    let mut value = settings.value().clone();
    let layout = &mut value["layouts"][1];
    layout["backgroundImages"] = json!({"left":"a.png"});
    layout["monitors"][0]["backgroundImage"] = json!("data:image/png;base64,abc");
    layout["monitors"][1]["startPageId"] = json!("b");
    layout["monitors"][1]["widgets"] = json!([{
        "id":"placed","type":"fuel","enabled":true,"hotkeys":false,"pageId":"b",
        "frame":{"x":2,"y":0,"width":120,"height":60}, "settings":{}
    }]);
    let mut screens = Screens::load(&Settings::checked(value).unwrap()).unwrap();
    screens.edit("pit").unwrap();
    let exported = screens.export_layout("race").unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&exported).unwrap();
    assert_eq!(document["kind"], "marble-trace-layout");
    assert!(document["layout"].get("backgroundImages").is_none());
    assert!(document["layout"]["monitors"][0]
        .get("backgroundImage")
        .is_none());
    document["layout"]["monitors"][0]["backgroundImage"] = json!("../../bad.png");
    screens
        .import_layout(&serde_json::to_vec(&document).unwrap(), "imported", 30)
        .unwrap();
    assert_eq!(screens.active().unwrap().id, "race");
    assert_eq!(screens.editor(), Some("pit"));
    assert_eq!(screens.layout("imported").unwrap().name, "Race");
    let left = screens.screen(&ScreenId::new("imported", "left")).unwrap();
    assert!(left.extra.get("backgroundImage").is_none());
    let pad = screens.screen(&ScreenId::new("imported", "pad")).unwrap();
    assert_eq!(pad.slug.as_deref(), Some("dash"));
    assert_eq!(pad.extra["background"], "#123456");
    assert_eq!(pad.last_page_id.as_deref(), Some("b"));
    assert_eq!(pad.widgets[0].hotkeys, Some(false));

    document["layout"]["monitors"][1]["widgets"][0]["pageId"] = json!("gone");
    assert!(screens
        .import_layout(&serde_json::to_vec(&document).unwrap(), "bad", 31)
        .is_err());
    document["layout"]["monitors"][1]["widgets"][0]["pageId"] = json!("b");
    document["layout"]["monitors"][1]["widgets"][0]["type"] = json!("unknown-widget");
    assert!(screens
        .import_layout(&serde_json::to_vec(&document).unwrap(), "bad", 31)
        .is_err());
    document["layout"]["monitors"][1]["widgets"][0]["type"] = json!("fuel");
    document["layout"]["monitors"][1]["widgets"][0]["settings"]["opacity"] = json!("opaque");
    assert!(screens
        .import_layout(&serde_json::to_vec(&document).unwrap(), "bad", 31)
        .is_err());
    document["layout"]["monitors"][1]["widgets"][0]["settings"] = json!({});
    document["layout"]["monitors"][1]["slug"] = json!("../bad");
    assert!(screens
        .import_layout(&serde_json::to_vec(&document).unwrap(), "bad", 31)
        .is_err());
    assert!(screens.layout("bad").is_none());
}

#[test]
fn auto_switch_prioritizes_car_rules_and_keeps_manual_selection_until_change() {
    let settings = fixture().unwrap();
    let mut value = settings.value().clone();
    value["autoSwitchRules"] = json!([
        {"id":"any","context":null,"carClass":null,"carId":null,"layoutId":"pit"},
        {"id":"class","context":"Race","carClass":"GT3","carId":null,"layoutId":"pit"},
        {"id":"car","context":null,"carClass":null,"carId":33,"layoutId":"race"}
    ]);
    let mut screens = Screens::load(&Settings::checked(value).unwrap()).unwrap();
    screens.edit("pit").unwrap();
    let racing = SwitchSituation::new(Some(RuleContext::Race), Some(33), Some("GT3"));
    assert_eq!(screens.layout_for(&racing), Some("race"));
    screens.observe_situation(Some(racing.clone()));
    assert_eq!(screens.active().unwrap().id, "race");
    screens.activate("pit").unwrap();
    screens.observe_situation(Some(racing));
    assert_eq!(screens.active().unwrap().id, "pit");
    screens.observe_situation(Some(SwitchSituation::new(
        Some(RuleContext::Qualify),
        Some(33),
        Some("GT3"),
    )));
    assert_eq!(screens.active().unwrap().id, "race");
    assert_eq!(screens.editor(), Some("pit"));
    assert_eq!(
        screens.add_rule(AutoRule {
            id: "duplicate".into(),
            context: None,
            car_class: None,
            car_id: Some(33),
            layout_id: "race".into(),
        }),
        Err(Error::Duplicate)
    );
    screens.remove_rule("any").unwrap();
    screens.remove_rule("car").unwrap();
    screens.observe_situation(Some(SwitchSituation::new(
        Some(RuleContext::Garage),
        Some(33),
        Some("GT3"),
    )));
    assert_eq!(screens.active().unwrap().id, "race");
    assert!(screens.hide_in_garage());
    screens.observe_situation(None);
    assert!(!screens.hide_in_garage());
}

#[test]
fn shared_background_survives_until_its_last_screen_reference_is_saved() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("backgrounds");
    std::fs::create_dir(&directory).unwrap();
    let name = "gpui-c6fdd0f6-6b3f-4e31-bf90-d39f05ff4b3b.png";
    let path = directory.join(name);
    std::fs::write(&path, "image content").unwrap();
    let mut profile = Profile::open(root.path()).unwrap();
    let mut value = fixture().unwrap().value().clone();
    value["layouts"][0]["backgroundImages"] = json!({"pad":name});
    value["layouts"][1]["monitors"][1]["backgroundImage"] = json!(name);
    profile.update(Settings::checked(value).unwrap()).unwrap();
    profile.flush().unwrap();

    let mut screens = Screens::load(profile.settings().unwrap()).unwrap();
    let pit = ScreenId::new("pit", "pad");
    assert_eq!(screens.background(&pit), Some(name));
    screens.set_background(&pit, None).unwrap();
    profile
        .update(screens.settings(profile.settings().unwrap()).unwrap())
        .unwrap();
    profile.flush().unwrap();
    assert!(path.exists());
    assert_eq!(screens.background(&pit), None);

    let race = ScreenId::new("race", "pad");
    screens.remove_screen(&race).unwrap();
    profile
        .update(screens.settings(profile.settings().unwrap()).unwrap())
        .unwrap();
    profile.flush().unwrap();
    assert!(!path.exists());
}

#[test]
fn switch_precedence_is_independent_of_rule_order_and_missing_displays() {
    let rules = [
        ("any", None, None, None),
        ("practice", Some(RuleContext::Practice), None, None),
        ("class", None, Some("GT3"), None),
        (
            "class-practice",
            Some(RuleContext::Practice),
            Some("GT3"),
            None,
        ),
        ("car", None, None, Some(33)),
        ("car-practice", Some(RuleContext::Practice), None, Some(33)),
    ];
    let practice = SwitchSituation::new(Some(RuleContext::Practice), Some(33), Some("GT3"));
    for reversed in [false, true] {
        let settings = fixture().unwrap();
        let mut screens = Screens::load(&settings).unwrap();
        let ordered = if reversed {
            rules.into_iter().rev().collect::<Vec<_>>()
        } else {
            rules.to_vec()
        };
        for (id, context, class, car_id) in ordered {
            screens.create_layout(id, id, 42, None).unwrap();
            screens
                .add_rule(AutoRule {
                    id: id.into(),
                    context,
                    car_class: class.map(str::to_owned),
                    car_id,
                    layout_id: id.into(),
                })
                .unwrap();
        }
        let missing_display = ScreenId::new("car-practice", "DISPLAY99");
        let bounds = Geometry {
            origin: Position { x: 0., y: 0. },
            width: 800.,
            height: 600.,
        };
        screens
            .add_physical_screen(&missing_display, bounds)
            .unwrap();
        screens.edit("pit").unwrap();
        screens.set_auto_switch_enabled(false);
        screens.observe_situation(Some(practice.clone()));
        assert_eq!(screens.active().unwrap().id, "race");
        assert_eq!(screens.layout_for(&practice), Some("car-practice"));
        screens.set_auto_switch_enabled(true);
        assert_eq!(screens.active().unwrap().id, "car-practice");
        assert_eq!(screens.editor(), Some("pit"));
        assert!(screens.screen(&missing_display).is_some());
        screens.remove_layout("car-practice").unwrap();
        assert_eq!(screens.active().unwrap().id, "car");
        assert!(screens
            .auto_rules()
            .iter()
            .all(|rule| rule.layout_id != "car-practice"));
        for (id, _, _, _) in rules.into_iter().rev().skip(1) {
            assert_eq!(screens.layout_for(&practice), Some(id));
            screens.remove_rule(id).unwrap();
        }
        assert_eq!(screens.layout_for(&practice), None);
        let all_practice = AutoRule {
            id: "redundant".into(),
            context: Some(RuleContext::Practice),
            car_class: None,
            car_id: None,
            layout_id: "pit".into(),
        };
        screens
            .add_rule(AutoRule {
                id: "fallback".into(),
                context: None,
                car_class: None,
                car_id: None,
                layout_id: "pit".into(),
            })
            .unwrap();
        screens.add_rule(all_practice).unwrap();
        assert_eq!(
            screens.rule_redundant("redundant", &switch_catalogue()),
            Some(vec!["fallback".into()])
        );
    }
}

#[test]
fn the_rule_picker_merges_live_models_and_keeps_retired_cars_out_of_new_rules() {
    let settings = fixture().unwrap();
    let mut screens = Screens::load(&settings).unwrap();
    let car = |car_id, name: &str, badge: &str, retired| SwitchCar {
        car_id,
        name: name.into(),
        badge: badge.into(),
        retired,
    };
    let catalogue = [
        car(14, "Catalogue fourteen", "GT3", false),
        car(20, "Retired twenty", "GT4", true),
    ];
    screens.set_live_switch_cars(vec![
        car(14, "Live fourteen", "", false),
        car(23, "Unlisted twenty-three", "TCR", false),
        car(20, "Live twenty", "GT4", false),
    ]);
    let mut draft = AutoRule {
        id: "draft".into(),
        layout_id: "race".into(),
        context: Some(RuleContext::Garage),
        car_class: Some("TCR".into()),
        car_id: None,
    };
    let options = screens.rule_cars(&catalogue, &draft);
    assert_eq!(
        options,
        [
            car(14, "Live fourteen", "GT3", false),
            car(23, "Unlisted twenty-three", "TCR", false),
        ]
    );
    assert!(!draft.allows_car(&options[0]));
    assert!(draft.allows_car(&options[1]));
    draft.choose_car(Some(23));
    assert_eq!(draft.car_class, None);
    assert_eq!(draft.car_id, Some(23));

    screens
        .rename_layout("race", "  Renamed on screen  ")
        .unwrap();
    assert_eq!(screens.active().unwrap().name, "Renamed on screen");
}

#[test]
fn overlay_gesture_stays_with_held_page_and_stale_movement_is_rejected() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let screen = ScreenId::new("race", "left");
    let original_page = screens.editor_page(&screen).unwrap().to_owned();
    screens.add_page(&screen, "other").unwrap();
    let widget = screens.add_widget(&screen, "other", "fuel").unwrap();
    screens.select(&screen, &original_page).unwrap();
    let now = Instant::now();
    screens
        .press(&screen, "other", "wheel", "page", now)
        .unwrap();
    let target = InstanceId {
        screen: screen.clone(),
        page: "other".into(),
        widget,
    };
    let frame = Geometry {
        origin: Position { x: 24., y: 30. },
        width: 120.,
        height: 60.,
    };
    let time = now + HOLD_DELAY;
    let token = screens
        .begin_geometry_at(GestureSource::Overlay, target, time)
        .unwrap();
    screens.update_geometry_at(token, frame, time).unwrap();
    screens.release("wheel", "page");
    assert_eq!(
        screens.update_geometry_at(
            token,
            Geometry {
                origin: Position::default(),
                ..frame
            },
            time
        ),
        Err(Error::Inactive),
    );
    screens.select(&screen, "other").unwrap();
    assert_eq!(screens.projection(&screen, time).unwrap()[0].frame.x, 24.);
}

#[test]
fn resize_rules_expose_only_the_handles_the_widget_can_use() {
    let edge_pairs = |kind: &str| {
        let axis = |edge| match edge {
            Edge::Start => -1,
            Edge::Fixed => 0,
            Edge::End => 1,
        };
        ResizeRule::for_widget(kind)
            .handles()
            .map(|handle| (axis(handle.horizontal), axis(handle.vertical)))
            .collect::<Vec<_>>()
    };
    let corners = [(-1, -1), (1, -1), (-1, 1), (1, 1)];
    for kind in ["crew-radio", "radio", "incident-tracker"] {
        assert_eq!(edge_pairs(kind), corners, "{kind}");
    }
    for kind in [
        "coach",
        "battery",
        "flat-flags",
        "engine-panel",
        "fuel",
        "timer",
        "pit-service",
        "wheel-to-wheel",
        "sector-matrix",
        "weather",
    ] {
        assert_eq!(edge_pairs(kind), [(-1, 0), (1, 0)], "{kind}");
    }
    let sides_and_corners = [(-1, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (1, 1)];
    for kind in [
        "g-meter",
        "proximity-radar",
        "race-dash",
        "input-trace",
        "invisible-dash",
    ] {
        assert_eq!(edge_pairs(kind), sides_and_corners, "{kind}");
    }
    assert_eq!(
        edge_pairs("standings"),
        [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1)
        ],
    );
}

#[test]
fn editor_outline_uses_intrinsic_size_only_for_the_axes_the_widget_sizes_itself() {
    let stored = Geometry {
        origin: Position { x: 10., y: 20. },
        width: 900.,
        height: 580.,
    };
    let drawn = Geometry {
        origin: Position::default(),
        width: 600.,
        height: 520.,
    };
    assert_eq!(
        ResizeRule::for_widget("standings").outline(stored, drawn),
        stored
    );
    assert_eq!(
        ResizeRule::for_widget("input-trace").outline(stored, drawn),
        stored
    );
    assert_eq!(
        ResizeRule::for_widget("coach").outline(stored, drawn),
        Geometry {
            height: 520.,
            ..stored
        }
    );
    assert_eq!(
        ResizeRule::for_widget("crew-radio").outline(stored, drawn),
        Geometry {
            origin: stored.origin,
            ..drawn
        }
    );
}

#[test]
fn editor_rows_keep_the_group_for_disabled_copies_only_on_its_own_page() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let left = ScreenId::new("race", "left");
    let page = screens.editor_page(&left).unwrap().to_owned();
    let original = screens.add_widget(&left, &page, "fuel").unwrap();
    let copy = screens.duplicate(&left, &original).unwrap();
    let panel = PanelTarget::Instance {
        layout: left.layout.clone(),
        widget: copy.clone(),
    };
    screens
        .edit_widget(&panel, WidgetEdit::Enabled(false))
        .unwrap();
    let row_ids = |screens: &Screens, kept| {
        screens.placed_editor_screens("race", Some("left"), kept)[0]
            .rows
            .iter()
            .map(|row| row.widget.id.clone())
            .collect::<Vec<_>>()
    };
    let empty = Default::default();
    assert_eq!(
        row_ids(&screens, &empty),
        vec![original.clone(), copy.clone()]
    );
    screens.disable(&left, &page, "fuel").unwrap();
    assert!(row_ids(&screens, &empty).is_empty());
    let kept = std::collections::HashSet::from([InstanceId {
        screen: left.clone(),
        page: page.clone(),
        widget: copy.clone(),
    }]);
    assert_eq!(row_ids(&screens, &kept), vec![original, copy]);
    screens.add_page(&left, "next").unwrap();
    assert!(row_ids(&screens, &kept).is_empty());
}

#[test]
fn drag_commands_share_grid_clamping_and_keep_the_resize_origin() {
    let start = Geometry {
        origin: Position { x: 25., y: 30. },
        width: 120.,
        height: 60.,
    };
    let area = Geometry {
        origin: Position::default(),
        width: 200.,
        height: 100.,
    };
    let grid = EditorGrid {
        shown: false,
        snap: true,
        step: 20,
    };
    let move_widget = WidgetDrag::Move {
        start,
        drawn: start,
        rule: ResizeRule::Free,
    };
    assert_eq!(
        move_widget
            .frame(Position { x: 150., y: -300. }, grid, Some(area), false)
            .origin,
        Position { x: 80., y: 0. }
    );
    let resize = WidgetDrag::Resize(Resize {
        start,
        drawn: start,
        design: start,
        handle: Handle {
            horizontal: Edge::End,
            vertical: Edge::Fixed,
        },
        rule: ResizeRule::Free,
        pitch: None,
    });
    let next = resize.frame(Position { x: 30., y: 20. }, grid, Some(area), true);
    assert_eq!(
        next,
        Geometry {
            width: 150.,
            height: 75.,
            ..start
        }
    );
}

#[test]
fn editor_widget_geometry_resolves_the_steering_plate_from_saved_settings() {
    let settings = fixture().unwrap();
    let mut profile = settings.value().clone();
    profile["widgetTemplates"]["input-trace"] = json!({
        "enabled":false, "size":{"width":320,"height":120}, "settings":{}
    });
    let mut screens = Screens::load(&Settings::checked(profile).unwrap()).unwrap();
    let left = ScreenId::new("race", "left");
    let page = screens.editor_page(&left).unwrap().to_owned();
    let id = screens.add_widget(&left, &page, "input-trace").unwrap();
    let target = PanelTarget::Instance {
        layout: left.layout,
        widget: id,
    };
    let steering = |screens: &Screens| {
        let widget = screens.panel_widget(&target).unwrap();
        EditorWidgetGeometry::from(&widget).outline == WidgetOutline::SteeringPlate
    };
    assert!(steering(&screens));
    screens
        .edit_widget(
            &target,
            WidgetEdit::Setting("showSteering".into(), false.into()),
        )
        .unwrap();
    assert!(!steering(&screens));
}

#[test]
fn overlay_editor_owns_only_physical_screens_and_rejects_stale_catalog_targets() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    let now = Instant::now();
    let pad = ScreenId::new("race", "pad");
    assert!(screens.overlay_editor_screen("pad", now).is_none());
    assert_eq!(
        screens.add_overlay_widget(&pad, "first", "fuel", now),
        Err(Error::Inactive)
    );
    let physical = screens.overlay_editor_screen("left", now).unwrap();
    let (screen, page) = (physical.id, physical.page.to_owned());
    screens
        .add_overlay_widget(&screen, &page, "fuel", now)
        .unwrap();
    screens.activate("pit").unwrap();
    assert_eq!(
        screens.add_overlay_widget(&screen, &page, "fuel", now),
        Err(Error::Inactive)
    );
    assert_eq!(screens.projection(&screen, now).unwrap().len(), 1);
}

#[test]
fn editor_monitor_picker_lists_attached_before_remote_and_removes_only_the_selected_screen() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    screens.edit("race").unwrap();
    let left = ScreenId::new("race", "left");
    let remote = ScreenId::new("race", "pad");
    screens.add_widget(&remote, "first", "fuel").unwrap();
    let disabled = screens.add_widget(&remote, "b", "fuel").unwrap();
    screens
        .edit_widget(
            &PanelTarget::Instance {
                layout: "race".into(),
                widget: disabled,
            },
            WidgetEdit::Enabled(false),
        )
        .unwrap();
    let attached = [
        (
            "other".to_string(),
            Geometry {
                origin: Position { x: 0., y: 0. },
                width: 1000.,
                height: 600.,
            },
        ),
        (
            "left".to_string(),
            Geometry {
                origin: Position { x: -500., y: 0. },
                width: 500.,
                height: 300.,
            },
        ),
    ];
    let choices = screens.editor_monitor_choices(&attached);
    assert_eq!(
        choices
            .iter()
            .map(|choice| choice.id.name.as_str())
            .collect::<Vec<_>>(),
        ["other", "left", "pad"]
    );
    assert_eq!(choices[0].kind, EditorMonitorKind::Attached);
    assert_eq!(choices[1].id, left);
    assert_eq!(
        choices[2].kind,
        EditorMonitorKind::Remote { widget_count: 1 }
    );
    screens.choose_editor_monitor(&choices[0]).unwrap();
    assert!(screens.screen(&choices[0].id).is_some());
    screens.remove_editor_monitor(&remote).unwrap();
    assert!(screens.screen(&remote).is_none());
    assert!(screens.screen(&ScreenId::new("pit", "pad")).is_some());
    screens.edit("pit").unwrap();
    assert_eq!(
        screens.choose_editor_monitor(&choices[0]),
        Err(Error::Inactive)
    );
}

#[test]
fn editor_page_picker_adds_and_selects_on_its_own_screen_and_wraps() {
    let mut screens = Screens::load(&fixture().unwrap()).unwrap();
    screens.edit("race").unwrap();
    let right = ScreenId::new("race", "pad");
    let left = ScreenId::new("race", "left");
    let before = screens.editor_page_picker(&left).unwrap();
    assert!(!before.can_cycle());
    screens.add_editor_page(&right, "four").unwrap();
    let after = screens.editor_page_picker(&right).unwrap();
    assert_eq!(after.selected, "four");
    assert_eq!(after.pages[3].number, 4);
    assert_eq!(after.pages[3].name, "");
    screens.cycle_editor_page(&right, Direction::Next).unwrap();
    assert_eq!(
        screens.editor_page_picker(&right).unwrap().selected,
        "first"
    );
    screens.select_editor_page(&right, "b").unwrap();
    assert_eq!(screens.editor_page_picker(&right).unwrap().selected, "b");
    assert_eq!(screens.editor_page_picker(&left).unwrap().pages.len(), 1);
    screens.edit("pit").unwrap();
    assert_eq!(
        screens.select_editor_page(&right, "c"),
        Err(Error::Inactive)
    );
    assert_eq!(
        screens.add_editor_page(&right, "late"),
        Err(Error::Inactive)
    );
}

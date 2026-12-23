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

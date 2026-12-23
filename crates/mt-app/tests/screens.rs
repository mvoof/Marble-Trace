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

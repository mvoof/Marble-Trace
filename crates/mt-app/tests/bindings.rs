use std::time::Instant;

use mt_app::{
    bindings::{Bindings, Command},
    profile::Settings,
    screens::{ScreenId, Screens, HOLD_DELAY},
};
use mt_hotkeys::assignments::ActionEdge;
use mt_input::identity::DeviceIdentity;
use mt_model::app::hotkeys::{Binding, HotkeyEffect};
use serde_json::json;

fn key(name: &str) -> Binding {
    Binding::Keyboard {
        accelerator: name.into(),
    }
}

fn button(device_id: &str, number: u32) -> Binding {
    Binding::Device {
        device_id: device_id.into(),
        button: number,
    }
}

fn model(settings: Option<&Settings>, screens: Option<&Screens>) -> Bindings {
    let mut model = Bindings::new(settings, |key| Some(key.to_string()));
    model.refresh(screens.map_or(&[], Screens::layouts), &["standings".into()]);
    model
}

fn fixture() -> std::io::Result<Settings> {
    let frame = json!({"x":0,"y":0,"width":200,"height":120});
    Settings::checked(json!({
        "app":{}, "units":{"system":"metric"}, "widgetTemplates":{},
        "activeLayoutId":"layout é",
        "bindings":{"future:action":[]},
        "layouts":[{
            "id":"layout é", "name":"Test", "createdAt":0,
            "monitors":[{
                "name":"Side: screen", "kind":"remote", "slug":"tablet",
                "bounds":frame,
                "pages":[{"id":"first","name":"First"},{"id":"next#","name":"Next"}],
                "widgets":[
                    {"id":"legacy","type":"standings","enabled":true,"frame":frame,"settings":{}},
                    {"id":"unmarked","type":"standings","enabled":true,"hotkeys":false,"frame":frame,"settings":{}},
                    {"id":"other-page","type":"standings","enabled":true,"pageId":"next#","frame":frame,"settings":{}}
                ]
            }]
        }]
    }))
}

#[test]
fn push_to_talk_is_observable_and_releases_when_device_or_game_goes_away() {
    let mut model = model(None, None);
    let talk = "app:push-to-talk";
    model.add(talk, button("rig", 9));
    let state = model.push_to_talk();
    let now = Instant::now();

    assert!(model
        .edge(button("rig", 9), true, None, false, now)
        .actions
        .is_empty());
    model.edge(button("rig", 9), false, None, false, now);
    let down = model.edge(button("rig", 9), true, None, true, now);
    model.apply(&down.actions[0], None, now);
    assert!(*state.borrow());

    let disconnected = model.disconnect("rig");
    model.apply(&disconnected[0], None, now);
    assert!(!*state.borrow());

    let down = model.edge(button("rig", 9), true, None, true, now);
    model.apply(&down.actions[0], None, now);
    let lost = model.lost_connection();
    model.apply(&lost[0], None, now);
    assert!(!*state.borrow());
    assert!(model
        .edge(button("rig", 9), true, None, true, now)
        .actions
        .is_empty());
}

#[test]
fn toggle_interact_accepts_a_second_assigned_key_before_the_first_is_released() {
    let mut model = model(None, None);
    let interact = "app:toggle-interact-mode";
    model.add(interact, key("F6"));
    let now = Instant::now();
    for binding in [key("F8"), key("F6")] {
        let edges = model.edge(binding, true, None, false, now).actions;
        assert!(matches!(
            model.apply(&edges[0], None, now),
            Some(Command::Dispatch(HotkeyEffect::InteractMode, true))
        ));
    }
    assert!(model
        .edge(key("F8"), false, None, false, now)
        .actions
        .is_empty());
}

#[test]
fn holding_a_page_uses_encoded_ids_and_disconnect_restores_the_previous_page() {
    let settings = fixture().unwrap();
    let mut screens = Screens::load(&settings).unwrap();
    let mut model = model(Some(&settings), Some(&screens));
    let page = "screen-pages:hold:layout%20%C3%A9:Side%3A%20screen:next%23";
    let target = ScreenId::new("layout é", "Side: screen");
    let now = Instant::now();

    assert_eq!(model.target_label(page), Some("Test · Side: screen · Next"));
    model.add(page, button("rig", 1));
    let down = model.edge(button("rig", 1), true, Some(&screens), false, now);
    assert!(matches!(
        model.apply(&down.actions[0], Some(&mut screens), now),
        Some(Command::HeldPage)
    ));
    assert_eq!(screens.visible(&target, now), Some("first"));
    assert_eq!(screens.visible(&target, now + HOLD_DELAY), Some("next#"));
    for release in model.disconnect("rig") {
        model.apply(&release, Some(&mut screens), now + HOLD_DELAY);
    }
    assert_eq!(screens.visible(&target, now + HOLD_DELAY), Some("first"));
}

#[test]
fn visibility_targets_only_marked_instances_on_displayed_pages_including_remote_screens() {
    let settings = fixture().unwrap();
    let mut screens = Screens::load(&settings).unwrap();
    let model = model(Some(&settings), Some(&screens));
    let target = ScreenId::new("layout é", "Side: screen");
    let now = Instant::now();
    let toggle = ActionEdge {
        id: "widget:standings:toggle-visibility".into(),
        pressed: true,
    };
    assert!(matches!(
        model.apply(&toggle, Some(&mut screens), now),
        Some(Command::ScreensChanged)
    ));
    let enabled = screens
        .screen(&target)
        .unwrap()
        .widgets
        .iter()
        .map(|widget| widget.enabled)
        .collect::<Vec<_>>();
    assert_eq!(enabled, [false, true, true]);
}

#[test]
fn reconnected_id_is_rewritten_once_without_losing_unknown_actions() {
    let settings = fixture().unwrap();
    let mut stored = settings.value().clone();
    let physical = DeviceIdentity {
        id: "new".into(),
        vendor_id: 0x1234,
        product_id: 0x4321,
        product_name: "Rig".into(),
        button_count: 16,
    };
    let mut old = physical.to_device(false);
    old.id = "old".into();
    stored["inputDevices"] = json!([old]);
    stored["bindings"]["future:action"] = json!([button("old", 3)]);
    stored["bindings"]["app:toggle-drag-mode"] = json!([button("old", 5)]);
    let stored = Settings::checked(stored).unwrap();
    let mut model = model(Some(&stored), None);
    model.observe_devices(vec![physical]);
    let saved = model.persist(&stored).unwrap();
    assert_eq!(
        saved.value()["bindings"]["future:action"],
        json!([button("new", 3)])
    );
    assert_eq!(
        saved.value()["bindings"]["app:toggle-drag-mode"],
        json!([button("new", 5)])
    );
    assert_eq!(model.devices().len(), 1);
    assert_eq!(model.devices()[0].id, "new");
    assert!(model
        .edge(button("new", 3), true, None, false, Instant::now())
        .actions
        .is_empty());
}

#[test]
fn closing_key_search_drains_an_unassigned_device_button() {
    let mut model = model(None, None);
    let now = Instant::now();
    let free = button("rig", 9);
    model.set_capture(true);
    let captured = model.edge(free.clone(), true, None, false, now);
    assert_eq!(captured.captured, Some(free.clone()));
    model.set_capture(false);

    assert!(model.device_polling_required());
    model.edge(free, false, None, false, now);
    assert!(!model.device_polling_required());
    let keyboard = model.edge(key("F9"), true, None, false, now);
    assert_eq!(
        keyboard.actions,
        [ActionEdge {
            id: "app:toggle-drag-mode".into(),
            pressed: true,
        }],
    );
}

#[test]
fn cancel_and_repeat_capture_then_disconnect_return_to_idle() {
    let mut model = model(None, None);
    let now = Instant::now();
    let first = button("rig", 9);
    let second = button("rig", 10);

    assert!(!model.device_polling_required());
    model.set_capture(true);
    assert!(model.device_polling_required());
    model.set_capture(false);
    assert!(!model.device_polling_required());

    model.set_capture(true);
    assert_eq!(
        model.edge(first.clone(), true, None, false, now).captured,
        Some(first.clone())
    );
    model.set_capture(false);
    model.set_capture(true);
    assert!(model.edge(first, true, None, false, now).captured.is_none());
    assert_eq!(
        model.edge(second.clone(), true, None, false, now).captured,
        Some(second)
    );
    model.set_capture(false);
    assert!(model.device_polling_required());
    model.disconnect("rig");
    assert!(!model.device_polling_required());
    assert_eq!(
        model.edge(key("F9"), true, None, false, now).actions.len(),
        1
    );
}

#[test]
fn removing_the_last_assignment_during_capture_still_drains_its_release() {
    let mut model = model(None, None);
    let now = Instant::now();
    let source = button("rig", 9);
    let action = "app:push-to-talk";

    model.add(action, source.clone());
    assert!(model.device_polling_required());
    model.set_capture(true);
    model.edge(source.clone(), true, None, true, now);
    model.set_capture(false);
    model.remove(action, &source);
    assert!(model.device_polling_required());
    model.edge(source, false, None, true, now);
    assert!(!model.device_polling_required());
}

#[test]
fn interact_hold_releases_only_after_last_binding_and_requires_a_new_press() {
    use mt_model::app::hotkeys::InteractHotkeyMode;

    let mut model = model(None, None);
    let interact = "app:toggle-interact-mode";
    model.set_interact_behavior(InteractHotkeyMode::Hold);
    model.refresh(&[], &[]);
    let wheel = button("wheel", 4);
    let keyboard = key("F8");
    model.add(interact, wheel.clone());
    let now = Instant::now();

    assert_eq!(
        model
            .edge(wheel.clone(), true, None, false, now)
            .actions
            .len(),
        1
    );
    assert!(model
        .edge(keyboard.clone(), true, None, false, now)
        .actions
        .is_empty());
    assert!(model.disconnect("wheel").is_empty());
    assert_eq!(model.interaction_hold_source(), Some(&keyboard));
    assert_eq!(
        model
            .edge(keyboard.clone(), false, None, false, now)
            .actions,
        vec![ActionEdge {
            id: interact.into(),
            pressed: false
        },]
    );

    model.seed_down(wheel.clone());
    assert!(model
        .edge(wheel.clone(), true, None, false, now)
        .actions
        .is_empty());
    assert!(model
        .edge(wheel.clone(), false, None, false, now)
        .actions
        .is_empty());
    assert_eq!(
        model
            .edge(wheel.clone(), true, None, false, now)
            .actions
            .len(),
        1
    );

    model.cancel_interaction_hold();
    assert!(model
        .edge(wheel.clone(), true, None, false, now)
        .actions
        .is_empty());
    assert_eq!(
        model
            .edge(keyboard.clone(), true, None, false, now)
            .actions
            .len(),
        1
    );
    assert!(model
        .edge(wheel, false, None, false, now)
        .actions
        .is_empty());
    assert_eq!(
        model.remove(interact, &keyboard),
        vec![ActionEdge {
            id: interact.into(),
            pressed: false
        }]
    );
}

#[test]
fn device_release_clears_the_interact_banner_after_the_other_source_is_released() {
    use mt_app::interaction::{HudMode, InteractExit, Interaction};
    use mt_model::app::hotkeys::InteractHotkeyMode;

    let mut bindings = model(None, None);
    let behavior = InteractHotkeyMode::Hold;
    bindings.set_interact_behavior(behavior);
    let device = button("wheel", 4);
    let keyboard = key("F8");
    bindings.add("app:toggle-interact-mode", device.clone());
    let mut mode = Interaction::default();
    let now = Instant::now();
    for (binding, pressed, hint, active) in [
        (keyboard.clone(), true, "F8", true),
        (device.clone(), true, "button 5", true),
        (keyboard, false, "F8", true),
        (device, false, "button 5", false),
    ] {
        for edge in bindings.edge(binding, pressed, None, false, now).actions {
            if let Some(Command::Dispatch(HotkeyEffect::InteractMode, pressed)) =
                bindings.apply(&edge, None, now)
            {
                mode.hotkey_interact(pressed, behavior, 15, hint.into(), now);
            }
        }
        if bindings
            .interaction_hold_source()
            .is_some_and(|source| matches!(source, Binding::Device { .. }))
        {
            mode.update_hold_label("button 5".into());
            assert_eq!(mode.exit(), Some(&InteractExit::Release("button 5".into())));
        }
        assert_eq!(mode.mode() == HudMode::Interact, active);
        assert_eq!(mode.exit().is_some(), active);
    }
}

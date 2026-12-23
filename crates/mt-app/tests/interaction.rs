use std::time::{Duration, Instant};

use mt_app::interaction::{HudMode, Interaction};
use mt_model::app::hotkeys::InteractHotkeyMode;

#[test]
fn hold_has_no_deadline_and_manual_interaction_survives_release() {
    let now = Instant::now();
    let mut modes = Interaction::default();
    modes.hotkey_interact(true, InteractHotkeyMode::Hold, 15, "F8".into(), now);
    assert_eq!(modes.mode(), HudMode::Interact);
    assert!(modes.deadline().is_none());
    modes.hotkey_interact(false, InteractHotkeyMode::Hold, 15, String::new(), now);
    assert_eq!(modes.mode(), HudMode::Normal);
    modes.toggle(HudMode::Interact, InteractHotkeyMode::Hold, 15, now);
    modes.hotkey_interact(false, InteractHotkeyMode::Hold, 15, String::new(), now);
    assert_eq!(modes.mode(), HudMode::Interact);
}

#[test]
fn hide_all_blocks_interaction_but_keeps_editing_and_old_deadlines_are_ignored() {
    let now = Instant::now();
    let mut modes = Interaction::default();
    modes.hotkey_interact(true, InteractHotkeyMode::Toggle, 15, "F8".into(), now);
    let deadline = modes.deadline().unwrap();
    assert_eq!(deadline, now + Duration::from_secs(15));
    modes.toggle(HudMode::Drag, InteractHotkeyMode::Toggle, 15, now);
    modes.expire(deadline);
    assert_eq!(modes.mode(), HudMode::Drag);
    modes.set_hidden(true);
    modes.hotkey_interact(true, InteractHotkeyMode::Toggle, 15, "F8".into(), now);
    assert_eq!(modes.mode(), HudMode::Drag);
    modes.set_hidden(false);
    modes.hotkey_interact(true, InteractHotkeyMode::Toggle, 15, "F8".into(), now);
    modes.set_hidden(true);
    assert_eq!(modes.mode(), HudMode::Normal);
}

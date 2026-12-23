use std::time::{Duration, Instant};

use mt_model::app::hotkeys::InteractHotkeyMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudMode {
    #[default]
    Normal,
    Drag,
    Interact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InteractExit {
    Settings,
    Release(String),
    Press(String),
}

#[derive(Default)]
pub struct Interaction {
    mode: HudMode,
    hidden: bool,
    exit: Option<InteractExit>,
    deadline: Option<Instant>,
}

impl Interaction {
    pub fn mode(&self) -> HudMode {
        self.mode
    }

    pub fn exit(&self) -> Option<&InteractExit> {
        self.exit.as_ref()
    }

    pub fn update_hold_label(&mut self, label: String) -> bool {
        let Some(InteractExit::Release(source)) = self.exit.as_mut() else {
            return false;
        };
        if *source == label {
            return false;
        }
        *source = label;
        true
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    pub fn reset(&mut self) {
        self.mode = HudMode::Normal;
        self.exit = None;
        self.deadline = None;
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
        if hidden && self.mode == HudMode::Interact {
            self.reset();
        }
    }

    pub fn expire(&mut self, now: Instant) {
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.reset();
        }
    }

    pub fn toggle(
        &mut self,
        mode: HudMode,
        behavior: InteractHotkeyMode,
        seconds: u32,
        now: Instant,
    ) {
        if mode == self.mode {
            self.reset();
        } else if mode == HudMode::Interact {
            self.start(InteractExit::Settings, behavior, seconds, now);
        } else {
            self.reset();
            self.mode = mode;
        }
    }

    pub fn hotkey_interact(
        &mut self,
        pressed: bool,
        behavior: InteractHotkeyMode,
        seconds: u32,
        source: String,
        now: Instant,
    ) {
        match (behavior, pressed) {
            (InteractHotkeyMode::Toggle, true) if self.mode == HudMode::Interact => self.reset(),
            (InteractHotkeyMode::Toggle, true) => {
                self.start(InteractExit::Press(source), behavior, seconds, now);
            }
            (InteractHotkeyMode::Hold, true) if self.mode != HudMode::Interact => {
                self.start(InteractExit::Release(source), behavior, seconds, now);
            }
            (InteractHotkeyMode::Hold, false)
                if matches!(self.exit, Some(InteractExit::Release(_))) =>
            {
                self.reset();
            }
            _ => {}
        }
    }

    fn start(
        &mut self,
        exit: InteractExit,
        behavior: InteractHotkeyMode,
        seconds: u32,
        now: Instant,
    ) {
        if self.hidden {
            return;
        }

        self.mode = HudMode::Interact;
        self.exit = Some(exit);
        self.deadline = (behavior == InteractHotkeyMode::Toggle && seconds > 0)
            .then(|| now + Duration::from_secs(u64::from(seconds)));
    }
}

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use windows::{
    core::{w, Error, Result},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

const SUBCLASS: usize = 0x4d54;
const RELEASE_TIMER: usize = SUBCLASS;
const RELEASE_POLL_MS: u32 = 8;
const LAYOUT_POLL_MS: u32 = 100;

#[derive(Debug)]
pub enum Event {
    Edge(String, bool),
    Cancel,
    RegistrationErrors(BTreeMap<String, String>),
}

struct Registered {
    name: String,
    key: u32,
    modifiers: u32,
}
struct State {
    layout: HKL,
    us: HKL,
    accelerators: BTreeSet<String>,
    track_layout: bool,
    registered: BTreeMap<i32, Registered>,
    held: BTreeMap<String, u32>,
    capture: bool,
    receiver: Box<dyn Fn(Event)>,
    errors: BTreeMap<String, String>,
}

thread_local! {
    static KEYBOARD: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Global registrations are owned by the UI thread and tied to the shell HWND.
pub struct Keyboard {
    hwnd: HWND,
    _thread: Rc<()>,
}

impl Keyboard {
    pub fn attach(hwnd: HWND, receiver: impl Fn(Event) + 'static) -> Result<Self> {
        // SAFETY: the live top-level HWND belongs to the calling thread.
        if !unsafe { SetWindowSubclass(hwnd, Some(messages), SUBCLASS, 0) }.as_bool() {
            return Err(Error::from_thread());
        }
        // SAFETY: the layout name is nul terminated. Flags do not request activation.
        let us = unsafe { LoadKeyboardLayoutW(w!("00000409"), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)) }
            .unwrap_or_default();
        KEYBOARD.replace(Some(State {
            layout: foreground_layout(),
            us,
            accelerators: BTreeSet::new(),
            track_layout: false,
            registered: BTreeMap::new(),
            held: BTreeMap::new(),
            capture: false,
            receiver: Box::new(receiver),
            errors: BTreeMap::new(),
        }));
        Ok(Self {
            hwnd,
            _thread: Rc::new(()),
        })
    }

    pub fn configure(&self, accelerators: impl IntoIterator<Item = String>) {
        KEYBOARD.with_borrow_mut(|state| {
            if let Some(state) = state {
                let accelerators = accelerators.into_iter().collect();
                if state.accelerators != accelerators {
                    state.accelerators = accelerators;
                    state.track_layout = state
                        .accelerators
                        .iter()
                        .any(|name| parse_chord(name).is_some_and(|chord| physical_key(chord.key)));
                    state.layout = foreground_layout();
                    state.refresh(self.hwnd);
                }
            }
        });
    }

    pub fn capture(&self, capture: bool) {
        KEYBOARD.with_borrow_mut(|state| {
            if let Some(state) = state {
                if state.capture != capture {
                    state.capture = capture;
                    state.layout = foreground_layout();
                    state.refresh(self.hwnd);
                }
            }
        });
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        if let Some(mut state) = KEYBOARD.take() {
            state.clear(self.hwnd);
        }
        // SAFETY: removes the exact subclass installed by this value.
        unsafe {
            let _ = RemoveWindowSubclass(self.hwnd, Some(messages), SUBCLASS);
        }
    }
}

impl State {
    fn clear(&mut self, hwnd: HWND) {
        for id in std::mem::take(&mut self.registered).into_keys() {
            // SAFETY: each ID was registered on this window by this thread.
            let _ = unsafe { UnregisterHotKey(Some(hwnd), id) };
        }
        // SAFETY: this timer ID belongs to this HWND, with no external callback.
        let _ = unsafe { KillTimer(Some(hwnd), RELEASE_TIMER) };
    }

    fn refresh(&mut self, hwnd: HWND) {
        if self.capture {
            self.clear(hwnd);
            self.schedule(hwnd);
            return;
        }

        let desired = self
            .accelerators
            .iter()
            .map(|name| {
                let chord = parse_chord(name).and_then(|chord| {
                    let mut key = code_vkey(chord.key)?;
                    if physical_key(chord.key) && !self.us.is_invalid() {
                        let mapped = translate_key(key, self.us, self.layout);
                        if mapped != 0 {
                            key = mapped;
                        }
                    }
                    Some((chord, key))
                });
                (name, chord)
            })
            .collect::<Vec<_>>();
        self.registered.retain(|id, registered| {
            if desired.iter().any(|(name, chord)| {
                **name == registered.name && chord.is_some_and(|(_, key)| key == registered.key)
            }) {
                return true;
            }
            // SAFETY: each ID was registered on this window by this thread.
            let _ = unsafe { UnregisterHotKey(Some(hwnd), *id) };
            false
        });

        let mut errors = BTreeMap::new();
        for (name, chord) in desired {
            if self
                .registered
                .values()
                .any(|registered| registered.name == *name)
            {
                continue;
            }
            let Some((chord, key)) = chord else {
                errors.insert(name.clone(), String::new());
                continue;
            };
            let Some(id) = (1..=0xbfff).find(|id| !self.registered.contains_key(id)) else {
                errors.insert(name.clone(), String::new());
                continue;
            };
            let mods = modifier_flags(chord.mods) | MOD_NOREPEAT;
            // SAFETY: the HWND belongs to the same live thread and the ID is unused.
            match unsafe { RegisterHotKey(Some(hwnd), id, mods, key) } {
                Ok(()) => {
                    self.registered.insert(
                        id,
                        Registered {
                            name: name.clone(),
                            key,
                            modifiers: mods.0 & !MOD_NOREPEAT.0,
                        },
                    );
                }
                Err(error) => {
                    errors.insert(name.clone(), error.message());
                }
            }
        }
        if self.errors != errors {
            self.errors = errors;
            (self.receiver)(Event::RegistrationErrors(self.errors.clone()));
        }
        self.schedule(hwnd);
    }

    fn schedule(&self, hwnd: HWND) {
        let interval = if !self.held.is_empty() {
            RELEASE_POLL_MS
        } else if !self.capture && self.track_layout {
            LAYOUT_POLL_MS
        } else {
            // SAFETY: this timer ID belongs to this HWND.
            let _ = unsafe { KillTimer(Some(hwnd), RELEASE_TIMER) };
            return;
        };
        // SAFETY: the window owns the timer, which posts WM_TIMER to the subclass.
        unsafe { SetTimer(Some(hwnd), RELEASE_TIMER, interval, None) };
    }

    fn press(&mut self, hwnd: HWND, name: String, key: u32) {
        self.release_up();
        if self.held.insert(name.clone(), key).is_none() {
            (self.receiver)(Event::Edge(name, true));
        }
        self.schedule(hwnd);
    }

    fn release_up(&mut self) {
        self.held.retain(|accelerator, key| {
            if key_down(*key) {
                return true;
            }
            (self.receiver)(Event::Edge(accelerator.clone(), false));
            false
        });
    }

    fn tick(&mut self, hwnd: HWND) {
        self.release_up();
        let layout = if self.track_layout {
            foreground_layout()
        } else {
            self.layout
        };
        if self.layout != layout {
            self.layout = layout;
            self.refresh(hwnd);
        } else if self.held.is_empty() {
            self.schedule(hwnd);
        }
    }
}

unsafe extern "system" fn messages(
    hwnd: HWND,
    message: u32,
    param: WPARAM,
    data: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let handled = KEYBOARD.with_borrow_mut(|slot| {
        let Some(state) = slot else { return false };
        match message {
            WM_HOTKEY => {
                if state.track_layout {
                    let layout = foreground_layout();
                    if state.layout != layout {
                        state.layout = layout;
                        state.refresh(hwnd);
                    }
                }
                let encoded_key = data.0 as u32;
                if let Some(registered) = state.registered.get(&(param.0 as i32)).filter(|key| {
                    key.key == encoded_key >> 16 && key.modifiers == encoded_key & 0x000f
                }) {
                    state.press(hwnd, registered.name.clone(), registered.key);
                    return true;
                }
            }
            WM_TIMER if param.0 == RELEASE_TIMER => {
                state.tick(hwnd);
                return true;
            }
            WM_INPUTLANGCHANGE => {
                state.layout = foreground_layout();
                state.refresh(hwnd);
            }
            WM_KILLFOCUS if state.capture => (state.receiver)(Event::Cancel),
            WM_KEYUP | WM_SYSKEYUP => {
                let key = param.0 as u32;
                state.held.retain(|name, held| {
                    if *held != key {
                        return true;
                    }
                    (state.receiver)(Event::Edge(name.clone(), false));
                    false
                });
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if state.capture => {
                let key = param.0 as u32;
                if data.0 & (1 << 30) != 0 {
                    return true;
                }
                if key == u32::from(VK_ESCAPE.0) {
                    (state.receiver)(Event::Cancel);
                } else if let Some(name) = capture_name(key, data, state.us) {
                    state.press(hwnd, name, key);
                }
                return true;
            }
            WM_NCDESTROY => {
                state.clear(hwnd);
                *slot = None;
                // SAFETY: this is the final callback on our subclass.
                let _ = unsafe { RemoveWindowSubclass(hwnd, Some(messages), id) };
            }
            _ => {}
        }
        false
    });
    if handled {
        return LRESULT(0);
    }
    // SAFETY: the untouched window message is forwarded to the existing chain.
    unsafe { DefSubclassProc(hwnd, message, param, data) }
}

fn foreground_layout() -> HKL {
    // SAFETY: reads the current foreground window without dereferencing any pointer.
    let window = unsafe { GetForegroundWindow() };
    // SAFETY: no process ID output is requested, and a destroyed window returns zero.
    let thread = unsafe { GetWindowThreadProcessId(window, None) };
    // SAFETY: zero falls back to the calling thread's current layout.
    unsafe { GetKeyboardLayout(thread) }
}

fn key_down(key: u32) -> bool {
    // SAFETY: uses a bounded virtual key and reads OS keyboard state.
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}

fn translate_key(key: u32, from: HKL, to: HKL) -> u32 {
    // SAFETY: converts bounded key codes using OS keyboard layout handles.
    let scan = unsafe { MapVirtualKeyExW(key, MAPVK_VK_TO_VSC_EX, Some(from)) };
    // SAFETY: the scan code came from Windows and the destination is an OS HKL.
    unsafe { MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, Some(to)) }
}

fn modifier_flags(mods: Modifiers) -> HOT_KEY_MODIFIERS {
    let mut flags = HOT_KEY_MODIFIERS(0);
    for (modifier, flag) in [
        (Modifiers::CONTROL, MOD_CONTROL),
        (Modifiers::ALT, MOD_ALT),
        (Modifiers::SHIFT, MOD_SHIFT),
        (Modifiers::SUPER, MOD_WIN),
    ] {
        if mods.contains(modifier) {
            flags |= flag;
        }
    }
    flags
}

fn physical_key(code: Code) -> bool {
    let name = code.to_string();
    name.starts_with("Key")
        || name.starts_with("Digit")
        || matches!(
            code,
            Code::Minus
                | Code::Equal
                | Code::BracketLeft
                | Code::BracketRight
                | Code::Backslash
                | Code::Semicolon
                | Code::Quote
                | Code::Backquote
                | Code::Comma
                | Code::Period
                | Code::Slash
                | Code::IntlBackslash
        )
}

fn code_vkey(code: Code) -> Option<u32> {
    let name = code.to_string();
    if let Some(letter) = name.strip_prefix("Key").filter(|letter| letter.len() == 1) {
        return letter.bytes().next().map(u32::from);
    }
    if let Some(digit) = name.strip_prefix("Digit") {
        return digit.bytes().next().map(u32::from);
    }
    if let Some(digit) = name
        .strip_prefix("Numpad")
        .and_then(|digit| digit.parse::<u32>().ok())
    {
        return Some(u32::from(VK_NUMPAD0.0) + digit);
    }
    if let Some(function) = name
        .strip_prefix('F')
        .and_then(|number| number.parse::<u32>().ok())
    {
        return Some(u32::from(VK_F1.0) + function - 1);
    }
    Some(u32::from(
        SPECIAL
            .iter()
            .find(|(special, _, _)| *special == code)?
            .1
             .0,
    ))
}

const SPECIAL: &[(Code, VIRTUAL_KEY, &str)] = &[
    (Code::Backspace, VK_BACK, "Backspace"),
    (Code::Tab, VK_TAB, "Tab"),
    (Code::Enter, VK_RETURN, "Return"),
    (Code::NumpadEnter, VK_RETURN, "NumpadEnter"),
    (Code::Escape, VK_ESCAPE, "Escape"),
    (Code::Space, VK_SPACE, "Space"),
    (Code::ArrowLeft, VK_LEFT, "ArrowLeft"),
    (Code::ArrowUp, VK_UP, "ArrowUp"),
    (Code::ArrowRight, VK_RIGHT, "ArrowRight"),
    (Code::ArrowDown, VK_DOWN, "ArrowDown"),
    (Code::PageUp, VK_PRIOR, "PageUp"),
    (Code::PageDown, VK_NEXT, "PageDown"),
    (Code::Home, VK_HOME, "Home"),
    (Code::End, VK_END, "End"),
    (Code::Insert, VK_INSERT, "Insert"),
    (Code::Delete, VK_DELETE, "Delete"),
    (Code::CapsLock, VK_CAPITAL, "CapsLock"),
    (Code::NumLock, VK_NUMLOCK, "NumLock"),
    (Code::ScrollLock, VK_SCROLL, "ScrollLock"),
    (Code::Pause, VK_PAUSE, "Pause"),
    (Code::PrintScreen, VK_SNAPSHOT, "PrintScreen"),
    (Code::NumpadAdd, VK_ADD, "NumpadAdd"),
    (Code::NumpadSubtract, VK_SUBTRACT, "NumpadSubtract"),
    (Code::NumpadMultiply, VK_MULTIPLY, "NumpadMultiply"),
    (Code::NumpadDivide, VK_DIVIDE, "NumpadDivide"),
    (Code::NumpadDecimal, VK_DECIMAL, "NumpadDecimal"),
    (Code::NumpadEqual, VIRTUAL_KEY(0x92), "NumpadEqual"),
    (Code::Minus, VK_OEM_MINUS, "Minus"),
    (Code::Equal, VK_OEM_PLUS, "Equal"),
    (Code::BracketLeft, VK_OEM_4, "BracketLeft"),
    (Code::BracketRight, VK_OEM_6, "BracketRight"),
    (Code::Backslash, VK_OEM_5, "Backslash"),
    (Code::IntlBackslash, VK_OEM_102, "IntlBackslash"),
    (Code::Semicolon, VK_OEM_1, "Semicolon"),
    (Code::Quote, VK_OEM_7, "Quote"),
    (Code::Backquote, VK_OEM_3, "Backquote"),
    (Code::Comma, VK_OEM_COMMA, "Comma"),
    (Code::Period, VK_OEM_PERIOD, "Period"),
    (Code::Slash, VK_OEM_2, "Slash"),
    (Code::AudioVolumeUp, VK_VOLUME_UP, "AudioVolumeUp"),
    (Code::AudioVolumeDown, VK_VOLUME_DOWN, "AudioVolumeDown"),
    (Code::AudioVolumeMute, VK_VOLUME_MUTE, "AudioVolumeMute"),
    (Code::MediaPlayPause, VK_MEDIA_PLAY_PAUSE, "MediaPlayPause"),
    (Code::MediaTrackNext, VK_MEDIA_NEXT_TRACK, "MediaTrackNext"),
    (
        Code::MediaTrackPrevious,
        VK_MEDIA_PREV_TRACK,
        "MediaTrackPrevious",
    ),
    (Code::MediaStop, VK_MEDIA_STOP, "MediaStop"),
];

fn capture_name(key: u32, data: LPARAM, us: HKL) -> Option<String> {
    let key = key as u16;
    let extended = data.0 & (1 << 24) != 0;
    let scan = ((data.0 >> 16) & 0xff) as u32 | if extended { 0xe000 } else { 0 };
    // SAFETY: the scan code is taken from a Win32 key message, the HKL from Windows.
    let physical = unsafe { MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, Some(us)) } as u16;
    let plain = if key == VK_RETURN.0 && extended {
        "NumpadEnter".into()
    } else if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&key) {
        format!("Numpad{}", key - VK_NUMPAD0.0)
    } else if (VK_F1.0..=VK_F24.0).contains(&key) {
        format!("F{}", key - VK_F1.0 + 1)
    } else if let Some(character) = char::from_u32(u32::from(physical))
        .filter(|character| character.is_ascii_uppercase() || character.is_ascii_digit())
    {
        character.to_string()
    } else {
        SPECIAL
            .iter()
            .find_map(|(code, vkey, name)| {
                let requested = if physical_key(*code) { physical } else { key };
                (vkey.0 == requested).then_some(*name)
            })?
            .to_string()
    };
    let mut result = String::new();
    for (vkey, modifier) in [
        (VK_CONTROL, "Control+"),
        (VK_SHIFT, "Shift+"),
        (VK_MENU, "Alt+"),
        (VK_LWIN, "Super+"),
    ] {
        if key_down(u32::from(vkey.0)) || (vkey == VK_LWIN && key_down(u32::from(VK_RWIN.0))) {
            result.push_str(modifier);
        }
    }
    result.push_str(&plain);
    Some(result)
}

fn parse_chord(name: &str) -> Option<HotKey> {
    if let Ok(chord) = name.parse() {
        return Some(chord);
    }
    let (prefix, key) = name.rsplit_once('+').unwrap_or(("", name));
    let code = SPECIAL
        .iter()
        .find(|(_, _, label)| label.eq_ignore_ascii_case(key.trim()))?
        .0;
    let modifiers = if prefix.is_empty() {
        None
    } else {
        Some(format!("{prefix}+F1").parse::<HotKey>().ok()?.mods)
    };
    Some(HotKey::new(modifiers, code))
}

pub fn canonical(name: &str) -> Option<String> {
    let chord = parse_chord(name)?;
    let mut parts = Vec::new();
    for (modifier, label) in [
        (Modifiers::CONTROL, "Control"),
        (Modifiers::SHIFT, "Shift"),
        (Modifiers::ALT, "Alt"),
        (Modifiers::SUPER, "Super"),
    ] {
        if chord.mods.contains(modifier) {
            parts.push(label.to_string());
        }
    }
    let code = chord.key.to_string();
    let code = code
        .strip_prefix("Key")
        .or_else(|| code.strip_prefix("Digit"))
        .unwrap_or(&code);
    parts.push(if chord.key == Code::Enter {
        "Return".into()
    } else {
        code.to_string()
    });
    Some(parts.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_legacy_accelerators_and_distinguishes_the_number_rows() {
        assert_eq!(
            canonical("ctrl+shift+keyp").as_deref(),
            Some("Control+Shift+P")
        );
        assert_eq!(canonical("ALT+RETURN").as_deref(), Some("Alt+Return"));
        assert_eq!(canonical("F9").as_deref(), Some("F9"));
        assert_eq!(canonical("Control").as_deref(), None);
        assert_eq!(canonical("Super+NUMPAD7").as_deref(), Some("Super+Numpad7"));
        assert_eq!(canonical("Super+Digit7").as_deref(), Some("Super+7"));
        assert_ne!(code_vkey(Code::Digit7), code_vkey(Code::Numpad7));
    }
}

use super::Event;
use anyhow::{ensure, Context as _, Result};
use futures::channel::mpsc::UnboundedSender;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    fs,
    io::{ErrorKind, Write},
    mem::size_of,
    path::Path,
};
use tempfile::NamedTempFile;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GetWindowPlacement, IsIconic, SetForegroundWindow, SetWindowPlacement, ShowWindow,
            SHOW_WINDOW_CMD, SIZE_MINIMIZED, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED,
            SW_SHOWMINNOACTIVE, WINDOWPLACEMENT, WM_NCDESTROY, WM_SIZE, WPF_RESTORETOMAXIMIZED,
        },
    },
};

const FILE: &str = "window-gpui.json";

thread_local! {
    static EVENTS: RefCell<Option<UnboundedSender<Event>>> = const { RefCell::new(None) };
}

pub(super) fn watch_minimize(hwnd: HWND, events: UnboundedSender<Event>) -> Result<()> {
    // SAFETY: hwnd belongs to this UI thread, and the callback keeps no borrowed data.
    let observed = unsafe { SetWindowSubclass(hwnd, Some(messages), 1, 0) }.as_bool();
    ensure!(observed, "Watch shell window state");
    EVENTS.replace(Some(events));
    Ok(())
}

unsafe extern "system" fn messages(
    hwnd: HWND,
    message: u32,
    param: WPARAM,
    data: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if message == WM_SIZE && param.0 as u32 == SIZE_MINIMIZED {
        EVENTS.with_borrow(|sender| {
            if let Some(sender) = sender {
                let _ = sender.unbounded_send(Event::ResetMode);
            }
        });
    } else if message == WM_NCDESTROY {
        EVENTS.replace(None);
        // SAFETY: unregister this exact callback on its own window during destruction.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(messages), id) };
    }

    // SAFETY: forward the untouched message within the registered callback.
    unsafe { DefSubclassProc(hwnd, message, param, data) }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Placement {
    normal: [i32; 4],
    maximized: bool,
}

impl Placement {
    pub fn load(directory: &Path) -> Result<Option<Self>> {
        match fs::read(directory.join(FILE)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub fn capture(hwnd: HWND) -> Result<Self> {
        let mut placement = empty();
        // SAFETY: hwnd belongs to the shell and placement has the required length.
        unsafe { GetWindowPlacement(hwnd, &mut placement) }?;
        let RECT {
            left,
            top,
            right,
            bottom,
        } = placement.rcNormalPosition;
        Ok(Self {
            normal: [left, top, right, bottom],
            maximized: placement.showCmd == SW_SHOWMAXIMIZED.0 as u32
                || placement.flags.contains(WPF_RESTORETOMAXIMIZED),
        })
    }

    pub fn save(self, directory: &Path) -> Result<()> {
        let mut output = NamedTempFile::new_in(directory)?;
        serde_json::to_writer(&mut output, &self)?;
        output.flush()?;
        output.as_file().sync_all()?;
        output
            .persist(directory.join(FILE))
            .context("Save window position")?;
        Ok(())
    }

    pub fn restore(self, hwnd: HWND, minimized: bool) -> Result<bool> {
        let [left, top, right, bottom] = self.normal;
        let normal = RECT {
            left,
            top,
            right,
            bottom,
        };
        // SAFETY: normal is a valid, initialized input rectangle.
        let monitor = unsafe { MonitorFromRect(&normal, MONITOR_DEFAULTTONULL) };
        if right <= left || bottom <= top || monitor.is_invalid() {
            return Ok(false);
        }

        let command = if minimized {
            SW_SHOWMINNOACTIVE
        } else if self.maximized {
            SW_SHOWMAXIMIZED
        } else {
            SW_SHOW
        };
        let mut placement = empty();
        placement.rcNormalPosition = normal;
        placement.showCmd = command.0 as u32;
        if minimized && self.maximized {
            placement.flags = WPF_RESTORETOMAXIMIZED;
        }
        // SAFETY: hwnd is the live shell. Windows can send synchronous messages here, so
        // callers release their GPUI borrow before using this function.
        unsafe { SetWindowPlacement(hwnd, &placement) }?;
        Ok(true)
    }
}

fn empty() -> WINDOWPLACEMENT {
    WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    }
}

pub fn show(hwnd: HWND, minimized: bool) {
    show_with(
        hwnd,
        if minimized {
            SW_SHOWMINNOACTIVE
        } else {
            SW_SHOW
        },
    );
}

pub fn hide(hwnd: HWND) {
    show_with(hwnd, SW_HIDE);
}

pub fn activate(hwnd: HWND) {
    // SAFETY: hwnd is the live shell.
    let minimized = unsafe { IsIconic(hwnd) }.as_bool();
    show_with(hwnd, if minimized { SW_RESTORE } else { SW_SHOW });
    // SAFETY: hwnd is visible and the request follows an explicit tray action.
    let _ = unsafe { SetForegroundWindow(hwnd) };
}

fn show_with(hwnd: HWND, command: SHOW_WINDOW_CMD) {
    // SAFETY: hwnd is the live shell. No GPUI borrow is held during synchronous messages.
    let _ = unsafe { ShowWindow(hwnd, command) };
}

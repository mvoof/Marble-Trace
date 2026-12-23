use anyhow::{bail, ensure, Result};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO},
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

pub fn handle(window: &Window) -> Result<HWND> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)?.as_raw() else {
        bail!("Expected a Win32 window");
    };
    Ok(HWND(handle.hwnd.get() as _))
}

pub fn show(window: &Window, monitor: u64) -> Result<()> {
    let hwnd = handle(window)?;
    // GPUI's Windows DisplayId contains the HMONITOR. Keep physical coordinates at mixed DPI.
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    ensure!(
        // SAFETY: the display handle comes from GPUI and info is writable for this call.
        unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut info) }.as_bool(),
        "Monitor disconnected"
    );
    let bounds = info.rcMonitor;
    // A zero Win32 style implicitly adds WS_CAPTION even for GPUI PopUp.
    // SAFETY: the popup is still hidden and owned by this UI thread.
    unsafe { SetWindowLongW(hwnd, GWL_STYLE, WS_POPUP.0 as i32) };
    // SAFETY: GPUI owns the hidden popup on this thread throughout setup.
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
    let flags = WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    // SAFETY: only extended style bits of our own popup are changed.
    unsafe { SetWindowLongW(hwnd, GWL_EXSTYLE, style | flags.0 as i32) };
    // SAFETY: the popup is layered and uses per-pixel alpha.
    unsafe { SetLayeredWindowAttributes(hwnd, Default::default(), 255, LWA_ALPHA) }?;
    // SAFETY: the monitor rectangle is in physical desktop pixels and hwnd is live.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            SWP_FRAMECHANGED
                | SWP_NOACTIVATE
                | SWP_SHOWWINDOW
                | SWP_NOSENDCHANGING
                | SWP_NOOWNERZORDER,
        )
    }?;
    let mut client = RECT::default();
    // SAFETY: the popup is live and client is writable.
    unsafe { GetClientRect(hwnd, &mut client) }?;
    ensure!(
        client.right == bounds.right - bounds.left && client.bottom == bounds.bottom - bounds.top,
        "Unexpected client area {client:?}"
    );
    // The synchronous WM_SIZE cannot re-enter GPUI during WindowHandle::update.
    // Replay the actual client size once the event loop owns the window again.
    let size = LPARAM(((client.bottom << 16) | client.right) as isize);
    // SAFETY: WM_SIZE contains two packed integers and no borrowed data.
    unsafe { PostMessageW(Some(hwnd), WM_SIZE, WPARAM(0), size) }?;
    // SAFETY: the popup is still owned by the borrowed GPUI window.
    let applied = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    let required = flags | WS_EX_TOPMOST;
    ensure!(
        applied & required.0 == required.0,
        "Missing overlay styles ({applied:#x})"
    );
    let mut actual = RECT::default();
    // SAFETY: actual is writable and hwnd belongs to window.
    unsafe { GetWindowRect(hwnd, &mut actual) }?;
    // SAFETY: the GPUI window is still borrowed.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    println!("Monitor {monitor}, {dpi} DPI, {actual:?}");
    ensure!(actual == bounds, "Expected {bounds:?}");
    Ok(())
}

//! Docking on Windows: the window registers as an "app bar", the same
//! mechanism the taskbar uses. Windows then reserves a strip down the left
//! edge of the screen, and other windows (Claude, even maximized) fit beside
//! it instead of covering it.

use std::mem::{size_of, zeroed};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::UI::Shell::{
    SHAppBarMessage, ABE_LEFT, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER, WM_APP};

fn appbar_data(hwnd: isize) -> APPBARDATA {
    // SAFETY: APPBARDATA is a plain C struct; all-zero is a valid starting value.
    let mut abd: APPBARDATA = unsafe { zeroed() };
    abd.cbSize = size_of::<APPBARDATA>() as u32;
    abd.hWnd = hwnd as HWND;
    abd.uCallbackMessage = WM_APP + 0x51;
    abd
}

/// The width the window looks on screen (without Windows' invisible resize border).
pub fn visible_width(hwnd: isize) -> Option<i32> {
    let mut r: RECT = unsafe { zeroed() };
    // SAFETY: passing a valid window handle and a correctly sized RECT.
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd as HWND,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut RECT as *mut _,
            size_of::<RECT>() as u32,
        )
    };
    (hr == 0).then(|| r.right - r.left)
}

/// Size of the invisible border on each side (left, top, right, bottom):
/// the gap between the window's full rectangle and the part drawn on screen.
fn invisible_border(hwnd: isize) -> (i32, i32, i32, i32) {
    let mut full: RECT = unsafe { zeroed() };
    let mut seen: RECT = unsafe { zeroed() };
    // SAFETY: valid window handle and correctly sized RECTs.
    let ok = unsafe {
        GetWindowRect(hwnd as HWND, &mut full) != 0
            && DwmGetWindowAttribute(
                hwnd as HWND,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                &mut seen as *mut RECT as *mut _,
                size_of::<RECT>() as u32,
            ) == 0
    };
    if !ok {
        return (0, 0, 0, 0);
    }
    let clamp = |v: i32| v.clamp(0, 32);
    (
        clamp(seen.left - full.left),
        clamp(seen.top - full.top),
        clamp(full.right - seen.right),
        clamp(full.bottom - seen.bottom),
    )
}

/// Reserves a strip `width` pixels wide down the left edge of the screen the
/// window is on, and moves the window into it. Safe to call again (for a new width).
pub fn dock_left(hwnd: isize, width: i32) -> Result<(), String> {
    let mut abd = appbar_data(hwnd);
    // SAFETY: Win32 calls with a valid window handle and correctly sized structs.
    unsafe {
        // Registering twice just returns FALSE; that's fine when re-docking.
        SHAppBarMessage(ABM_NEW, &mut abd);

        let monitor = MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            SHAppBarMessage(ABM_REMOVE, &mut abd);
            return Err("Could not find the screen this window is on.".into());
        }
        let screen = info.rcMonitor;

        abd.uEdge = ABE_LEFT;
        abd.rc = RECT { left: screen.left, top: screen.top, right: screen.left + width, bottom: screen.bottom };
        // Windows adjusts the strip around the taskbar and other side bars.
        SHAppBarMessage(ABM_QUERYPOS, &mut abd);
        abd.rc.right = abd.rc.left + width;
        SHAppBarMessage(ABM_SETPOS, &mut abd);

        // Windows draws an invisible resize border around the window. Make the
        // window that much bigger so the part you see fills the strip exactly.
        let (bl, bt, br, bb) = invisible_border(hwnd);
        let r = abd.rc;
        SetWindowPos(
            hwnd as HWND,
            std::ptr::null_mut(),
            r.left - bl,
            r.top - bt,
            (r.right - r.left) + bl + br,
            (r.bottom - r.top) + bt + bb,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    Ok(())
}

/// Is the window still filling its strip (left edge, top, `width` wide, down to
/// the taskbar)? `false` when Windows has moved or resized it, for example
/// after the screen wakes up or a display is added or removed.
pub fn in_strip(hwnd: isize, width: i32) -> bool {
    let mut seen: RECT = unsafe { zeroed() };
    // SAFETY: valid window handle and correctly sized structs.
    unsafe {
        if DwmGetWindowAttribute(
            hwnd as HWND,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut seen as *mut RECT as *mut _,
            size_of::<RECT>() as u32,
        ) != 0
        {
            return true; // can't tell: leave it alone
        }
        let monitor = MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return true;
        }
        let (screen, work) = (info.rcMonitor, info.rcWork);
        let near = |a: i32, b: i32| (a - b).abs() <= 3;
        // Left edge: at the screen edge, or just right of another side bar.
        seen.left >= screen.left - 3
            && seen.left <= work.left.max(screen.left) + 3
            && seen.top <= work.top + 3
            && near(seen.right - seen.left, width)
            && seen.bottom >= work.bottom - 3
    }
}

/// Is the left mouse button held down right now? A resize while it is held is
/// you dragging the window's edge; any other resize was made by Windows.
pub fn mouse_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    // SAFETY: plain query, no pointers. The top bit means "held down now".
    (unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } as u16 & 0x8000) != 0
}

/// Gives the reserved strip back to the other windows.
pub fn undock(hwnd: isize) {
    let mut abd = appbar_data(hwnd);
    // SAFETY: as above. Removing an unregistered window is harmless.
    unsafe {
        SHAppBarMessage(ABM_REMOVE, &mut abd);
    }
}

// ---------- making Claude fill the rest of the screen ----------

use windows_sys::Win32::Foundation::{CloseHandle, LPARAM};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, IsZoomed, ShowWindow, GWL_EXSTYLE, GW_OWNER, SW_MAXIMIZE, WS_EX_TOOLWINDOW,
};

/// File name of the program that owns a window, like `claude.exe`.
fn exe_name_of_window(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: valid window handle; the process handle is closed below.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().map(|s| s.to_ascii_lowercase())
    }
}

struct Search {
    monitor: windows_sys::Win32::Graphics::Gdi::HMONITOR,
    found: Vec<HWND>,
}

unsafe extern "system" fn collect_claude_window(hwnd: HWND, data: LPARAM) -> i32 {
    let search = &mut *(data as *mut Search);
    let is_main_window = IsWindowVisible(hwnd) != 0
        && GetWindow(hwnd, GW_OWNER).is_null()
        && (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW) == 0
        && GetWindowTextLengthW(hwnd) > 0;
    if is_main_window
        && MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) == search.monitor
        && exe_name_of_window(hwnd).as_deref() == Some("claude.exe")
    {
        search.found.push(hwnd);
    }
    1 // keep looking
}

/// Maximizes the Claude desktop app's window(s) on the same screen as the
/// docked organizer, so they fill the space beside it. Leaves minimized and
/// already-maximized windows alone. Returns how many were maximized.
pub fn maximize_claude_beside(own: isize) -> usize {
    // SAFETY: Win32 calls with valid handles; `search` outlives EnumWindows.
    unsafe {
        let mut search = Search {
            monitor: MonitorFromWindow(own as HWND, MONITOR_DEFAULTTONEAREST),
            found: Vec::new(),
        };
        EnumWindows(Some(collect_claude_window), &mut search as *mut Search as LPARAM);
        let mut count = 0;
        for hwnd in search.found {
            if hwnd != own as HWND && IsIconic(hwnd) == 0 && IsZoomed(hwnd) == 0 {
                ShowWindow(hwnd, SW_MAXIMIZE);
                count += 1;
            }
        }
        count
    }
}

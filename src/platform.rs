use crate::draw::Area;
use std::{ffi::OsString, mem::size_of, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    core::{w, Result, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
            WindowsAndMessaging::*,
        },
    },
};
pub const DATA: u32 = WM_APP + 11;
pub const CLICK: u32 = WM_APP + 12;
pub const CHANGE: u32 = WM_APP + 13;
pub const CLOSE: u32 = WM_APP + 14;
pub const SHOW: u32 = WM_APP + 15;
pub const DROP: u32 = WM_APP + 16;
pub const LEAVE: u32 = WM_APP + 17;
pub const SCROLL: u32 = WM_APP + 18;
pub const DPI: u32 = WM_APP + 19;
pub const RENDER_ERROR: u32 = WM_APP + 20;
const CLASS: PCWSTR = w!("FerryNative.Desktop");
const POPUP: PCWSTR = w!("FerryNative.Panel");
pub const HOVER: u32 = WM_APP + 21;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn tell(hwnd: HWND, msg: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            PCWSTR(wide(msg).as_ptr()),
            w!("FerryNative"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
pub fn confirm(hwnd: HWND, msg: &str) -> bool {
    unsafe {
        MessageBoxW(
            hwnd,
            PCWSTR(wide(msg).as_ptr()),
            w!("FerryNative"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
        ) == IDYES
    }
}
pub fn ping(id: usize) {
    unsafe {
        let _ = PostMessageW(HWND(id as _), DATA, WPARAM(0), LPARAM(0));
    }
}
pub fn running() -> bool {
    unsafe { FindWindowW(CLASS, None).is_ok() }
}
pub fn existing() -> bool {
    unsafe {
        if let Ok(h) = FindWindowW(CLASS, None) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != 0 {
                let _ = AllowSetForegroundWindow(pid);
            }
            let _ = PostMessageW(h, SHOW, WPARAM(0), LPARAM(0));
            return true;
        }
        false
    }
}
pub fn text(hwnd: HWND) -> String {
    unsafe {
        let mut s = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut s);
        String::from_utf16_lossy(&s[..n as usize])
    }
}
pub fn scale(n: i32, dpi: u32) -> i32 {
    (n * dpi as i32 + 48) / 96
}
pub unsafe fn invalidate(h: HWND) {
    let _ = InvalidateRect(h, None, false);
}
pub unsafe fn create(quick: bool) -> Result<(HWND, HWND)> {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    let name = if quick { POPUP } else { CLASS };
    let class = WNDCLASSW {
        hInstance: inst,
        lpszClassName: name,
        lpfnWndProc: Some(proc),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hIcon: LoadIconW(inst, PCWSTR(1 as *const u16))?,
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
        return Err(windows::core::Error::from_win32());
    }
    let h = CreateWindowExW(
        if quick {
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST
        } else {
            WS_EX_ACCEPTFILES
        },
        name,
        if quick {
            w!("快捷粘贴")
        } else {
            w!("FerryNative")
        },
        if quick {
            WS_POPUP | WS_CLIPCHILDREN
        } else {
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN
        },
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        700,
        460,
        None,
        None,
        inst,
        None,
    )?;
    let edit = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        w!("EDIT"),
        w!(""),
        WS_CHILD | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        0,
        0,
        80,
        24,
        h,
        None,
        inst,
        None,
    )?;
    SendMessageW(edit, 0x00C5, WPARAM(350), LPARAM(0));
    if quick {
        use windows::Win32::Graphics::Dwm::*;
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const _ as _,
            4,
        );
        let off = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as _, 4);
    } else {
        DragAcceptFiles(h, true);
    }
    Ok((h, edit))
}
pub unsafe fn font(edit: HWND, dpi: u32, quick: bool) -> HFONT {
    let f = CreateFontW(
        -scale(if quick { 14 } else { 15 }, dpi),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        0,
        0,
        CLEARTYPE_QUALITY.0 as u32,
        0,
        w!("Microsoft YaHei UI"),
    );
    SendMessageW(edit, WM_SETFONT, WPARAM(f.0 as _), LPARAM(1));
    f
}
pub unsafe fn bare_edit(edit: HWND, a: Area, hint: &str, dpi: u32, reset: bool) {
    if reset {
        let _ = SetWindowTextW(edit, w!(""));
    }
    let _ = MoveWindow(
        edit,
        scale(a.0, dpi),
        scale(a.1, dpi),
        scale(a.2, dpi),
        scale(a.3, dpi),
        true,
    );
    let cue = wide(hint);
    SendMessageW(edit, 0x1501, WPARAM(1), LPARAM(cue.as_ptr() as _)); // EM_SETCUEBANNER
    let _ = ShowWindow(edit, SW_SHOW);
    let _ = SetFocus(edit);
}
pub unsafe fn place_picker(h: HWND, expanded: bool) {
    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let _ = GetMonitorInfoW(monitor, &mut mi);
    let m = mi.rcWork;
    let (mw, mh) = (m.right - m.left, m.bottom - m.top);
    let mut dpi = GetDpiForWindow(h);
    let mut vertical = dpi;
    let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut vertical);
    let (width, height) = (
        scale(if expanded { 920 } else { 560 }, dpi).min(mw),
        scale(460, dpi).min(mh),
    );
    let _ = SetWindowPos(
        h,
        HWND_TOPMOST,
        m.left + (mw - width) / 2,
        m.top + (mh * 22 / 100).min(mh - height),
        width,
        height,
        SWP_NOACTIVATE,
    );
}
pub unsafe fn layout(h: HWND) {
    let display = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let _ = GetMonitorInfoW(display, &mut mi);
    let d = GetDpiForWindow(h);
    let (w, y) = (860, 568);
    let mut r = RECT {
        right: scale(w, d),
        bottom: scale(y, d),
        ..Default::default()
    };
    let _ = AdjustWindowRectExForDpi(
        &mut r,
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
        false,
        WS_EX_ACCEPTFILES,
        d,
    );
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let m = mi.rcWork;
    let flags = SWP_NOACTIVATE;
    let _ = SetWindowPos(
        h,
        HWND_NOTOPMOST,
        m.left + (m.right - m.left - width).max(0) / 2,
        m.top + (m.bottom - m.top - height).max(0) / 2,
        width,
        height,
        flags,
    );
}
pub unsafe fn files(h: HWND) -> Vec<String> {
    let mut buf = vec![0u16; 65536];
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: h,
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as _,
        lpstrTitle: w!("选择要发送的文件"),
        Flags: OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !GetOpenFileNameW(&mut dlg).as_bool() {
        return vec![];
    }
    let mut parts = buf
        .split(|ch| *ch == 0)
        .take_while(|part| !part.is_empty())
        .map(OsString::from_wide);
    let Some(first) = parts.next() else {
        return vec![];
    };
    let base = PathBuf::from(first);
    let mut list: Vec<_> = parts
        .map(|part| base.join(part).to_string_lossy().into_owned())
        .collect();
    if list.is_empty() {
        list.push(base.to_string_lossy().into_owned())
    }
    list
}
pub unsafe fn dropped(w: WPARAM) -> Vec<String> {
    let drop = HDROP(w.0 as _);
    let mut paths = Vec::new();
    for i in 0..DragQueryFileW(drop, u32::MAX, None) {
        let n = DragQueryFileW(drop, i, None);
        let mut buf = vec![0u16; n as usize + 1];
        if DragQueryFileW(drop, i, Some(&mut buf)) == n && n > 0 {
            paths.push(String::from_utf16_lossy(&buf[..n as usize]));
        }
    }
    DragFinish(drop);
    paths
}
pub unsafe fn paste(target: HWND) -> bool {
    if target.0.is_null() || !IsWindow(target).as_bool() {
        return false;
    }
    let _ = SetForegroundWindow(target);
    for _ in 0..35 {
        if GetForegroundWindow() == target
            && [VK_MENU, VK_CONTROL, VK_SHIFT, VK_RETURN, VK_LWIN, VK_RWIN]
                .iter()
                .all(|k| GetAsyncKeyState(k.0 as i32) >= 0)
        {
            let make = |vk, up| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        dwFlags: if up {
                            KEYEVENTF_KEYUP
                        } else {
                            KEYBD_EVENT_FLAGS(0)
                        },
                        ..Default::default()
                    },
                },
            };
            let seq = [
                make(VK_CONTROL, false),
                make(VK_V, false),
                make(VK_V, true),
                make(VK_CONTROL, true),
            ];
            return GetForegroundWindow() == target
                && SendInput(&seq, size_of::<INPUT>() as i32) == 4;
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
    false
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let post = |m| {
        let _ = PostMessageW(h, m, w, l);
    };
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            if r.right > 0
                && r.bottom > 0
                && !crate::draw::paint(h, (r.right as u32, r.bottom as u32, GetDpiForWindow(h)))
            {
                post(RENDER_ERROR)
            }
            let _ = EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CLOSE => post(CLOSE),
        WM_DESTROY => PostQuitMessage(0),
        WM_DROPFILES => post(DROP),
        WM_LBUTTONUP => post(CLICK),
        WM_MOUSEMOVE if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 => {
            post(HOVER)
        }
        WM_MOUSEWHEEL => post(SCROLL),
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            let _ = SetWindowPos(
                h,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            post(DPI)
        }
        WM_ACTIVATE if w.0 & 65535 == 0 => post(LEAVE),
        WM_COMMAND if w.0 >> 16 == EN_CHANGE as usize => post(CHANGE),
        _ => return DefWindowProcW(h, msg, w, l),
    }
    LRESULT(0)
}

use std::{
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use windows::{
    core::{w, Interface, PCWSTR},
    Win32::{
        System::{Com::*, Registry::*},
        UI::Shell::*,
    },
};

const SERVICE: &str = "FerryNative.Service.exe";
const SHORTCUT: &str = "FerryNative.lnk";
fn service_path() -> std::io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(SERVICE))
}

// The daemon owns the tray and a single hidden, managed Rust window.
pub fn launch() -> Result<(), &'static str> {
    start(true)
}
pub fn ensure_background() -> Result<(), &'static str> {
    if crate::platform::running() {
        return Ok(());
    }
    start(false)
}
fn start(show: bool) -> Result<(), &'static str> {
    let service = service_path().map_err(|_| "找不到安装目录。")?;
    let mut child = Command::new(&service)
        .current_dir(service.parent().unwrap())
        .spawn()
        .map_err(|_| "无法启动同目录的 FerryNative.Service.exe，请修复安装。")?;
    for i in 0..200 {
        if (show && crate::platform::existing()) || (!show && crate::platform::running()) {
            return Ok(());
        }
        if i >= 24 && matches!(child.try_wait(), Ok(Some(_))) {
            return Err("无法启动后台。请从系统托盘退出原版隔空贴或旧版 FerryNative，再重新打开。");
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    Err("后台尚未就绪，请稍后从托盘打开，或查看 PasteFerry 日志。")
}

fn link_path() -> windows::core::Result<PathBuf> {
    unsafe {
        let dir = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None)?;
        use std::os::windows::ffi::OsStringExt;
        let path = PathBuf::from(std::ffi::OsString::from_wide(dir.as_wide()));
        CoTaskMemFree(Some(dir.0.cast()));
        Ok(path.join(SHORTCUT))
    }
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
unsafe fn save_link(path: &Path, exe: &Path) -> windows::core::Result<()> {
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    link.SetPath(PCWSTR(wide(exe).as_ptr()))?;
    link.SetWorkingDirectory(PCWSTR(wide(exe.parent().unwrap()).as_ptr()))?;
    link.SetDescription(w!("FerryNative"))?;
    let file: IPersistFile = link.cast()?;
    file.Save(PCWSTR(wide(path).as_ptr()), true)
}
pub fn enabled() -> bool {
    link_path().is_ok_and(|p| p.is_file())
}
pub fn original_enabled() -> bool {
    unsafe {
        let mut size = 0u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            w!("PasteFerry"),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
            && size > 2
    }
}
pub fn set(on: bool) -> Result<(), &'static str> {
    let path = link_path().map_err(|_| "无法访问当前用户启动目录")?;
    if !on {
        if path.is_file() {
            std::fs::remove_file(path).map_err(|_| "移除启动快捷方式失败")?;
        }
        return Ok(());
    }
    if original_enabled() {
        return Err("请先在原版隔空贴中关闭开机启动，避免两套后台竞争。");
    }
    let service = service_path().map_err(|_| "无法定位后台")?;
    if !service.is_file() {
        return Err("找不到配套后台，请修复安装。");
    }
    unsafe {
        save_link(&path, &service).map_err(|_| "无法创建启动快捷方式")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_targets_service_without_arguments() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let dir = std::env::temp_dir().join(format!("FerryNative-{}-启动", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let path = dir.join(SHORTCUT);
            let target = dir.join(SERVICE);
            std::fs::write(&target, []).unwrap();
            save_link(&path, &target).unwrap();
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let file: IPersistFile = link.cast().unwrap();
            file.Load(PCWSTR(wide(&path).as_ptr()), STGM_READ).unwrap();
            let mut args = [0u16; 256];
            link.GetArguments(&mut args).unwrap();
            assert_eq!(args[0], 0);
            let data = std::fs::read(&path).unwrap();
            let needle: Vec<u8> = SERVICE
                .encode_utf16()
                .flat_map(|x| x.to_le_bytes())
                .collect();
            assert!(data.windows(needle.len()).any(|s| s == needle));
            drop(file);
            drop(link);
            CoUninitialize();
            std::fs::remove_file(path).unwrap();
            std::fs::remove_file(target).unwrap();
            std::fs::remove_dir(dir).unwrap();
        }
    }
}

//! MSI integration runs in a short-lived, non-elevated client, independent of the tray.
use std::{os::windows::process::CommandExt, path::Path, process::Command};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows::Win32::{Foundation::HWND, UI::Shell::SHChangeNotify};

const SCRIPT: &str = include_str!("../packaging/menu-install.ps1");

fn menu(root: &Path, operation: &str) -> bool {
    let Ok(system) = std::env::var("SystemRoot") else {
        return false;
    };
    let shell = Path::new(&system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    Command::new(&shell)
        .env("PSModulePath", shell.with_file_name("Modules"))
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            SCRIPT,
        ])
        .current_dir(root)
        .env("FERRY_INSTALL_DIR", root)
        .env("FERRY_MENU_OPERATION", operation)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .status()
        .is_ok_and(|s| s.success())
}

fn choices(args: &[String]) -> Option<(&'static str, Option<bool>)> {
    Some(match args.first()?.as_str() {
        "--setup-options" if args.len() == 3 => {
            let op = match args[1].as_str() {
                "menu=1" => "install",
                "menu=" | "menu=0" => "remove",
                _ => return None,
            };
            let login = match args[2].as_str() {
                "login=1" => true,
                "login=" | "login=0" => false,
                _ => return None,
            };
            (op, Some(login))
        }
        "--remove-menu" => ("remove", None),
        "--remove-menu-silent" => ("quiet", None),
        _ => return None,
    })
}

pub fn handle(args: &[String]) -> bool {
    let Some((operation, startup)) = choices(args) else {
        return false;
    };
    if let Some(on) = startup {
        if let Err(message) = crate::startup::set(on) {
            crate::platform::tell(HWND::default(), message);
        }
    }
    let ok = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|root| menu(root, operation)))
        .unwrap_or(false);
    if ok {
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    } else if operation != "quiet" {
        let msg = if operation == "install" {
            "未能启用一级菜单，可能已取消授权。仍可通过「显示更多选项」发送文件。"
        } else {
            "一级菜单或专用证书可能未完全移除。"
        };
        crate::platform::tell(HWND::default(), msg);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_combinations_are_independent() {
        for (menu, op) in [("menu=1", "install"), ("menu=", "remove")] {
            for (login, on) in [("login=1", true), ("login=", false)] {
                let args = ["--setup-options".into(), menu.into(), login.into()];
                assert_eq!(choices(&args), Some((op, Some(on))));
            }
        }
    }

    #[test]
    fn other_commands_do_not_run_setup() {
        assert!(!handle(&[]));
        assert!(!handle(&["--picker".into()]));
        assert!(!handle(&["--explorer-send".into()]));
        assert!(!handle(&["--setup-options".into()]));
    }

    #[test]
    fn verifies_menu_without_registration() {
        let root =
            std::env::temp_dir().join(format!("FerryNative-{}-验证 菜单", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let msix = root.join("FerryNative.Menu.msix");
        let dll = root.join("FerryNative.Menu.0.2.2.dll");
        std::fs::write(&dll, []).unwrap();
        std::fs::write(&msix, include_bytes!("../packaging/FerryNative.Menu.msix")).unwrap();
        let result = menu(&root, "verify");
        std::fs::remove_file(&msix).unwrap();
        std::fs::remove_file(&dll).unwrap();
        std::fs::remove_dir(&root).unwrap();
        assert!(result);
    }
}

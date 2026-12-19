#![windows_subsystem = "windows"]
mod pb {
    tonic::include_proto!("pasteferry.v1");
}
mod app;
mod backend;
mod draw;
mod picker;
mod platform;
mod prefs;
mod startup;
mod view;
use app::App;
use windows::Win32::{
    Foundation::*,
    System::Com::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let managed = args.iter().any(|s| s == "--picker");
    let paths: Vec<_> = args
        .into_iter()
        .filter(|s| std::path::Path::new(s).is_absolute() && std::path::Path::new(s).exists())
        .collect();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if !managed && platform::existing() {
            if !paths.is_empty() {
                platform::tell(HWND::default(), "前端已打开，请直接把文件拖入窗口。")
            }
            return;
        }
        if !managed {
            if let Err(message) = startup::launch() {
                platform::tell(HWND::default(), message);
            }
            CoUninitialize();
            return;
        }
        match platform::create(false).and_then(|main| Ok((main, platform::create(true)?))) {
            Ok(((h, edit), (popup, search))) => {
                let id = h.0 as usize;
                let (tx, rx) = backend::run(move || platform::ping(id));
                let mut main = App::new(h, edit, managed, false, tx.clone());
                let mut picker = App::new(popup, search, false, true, tx);
                main.start(managed, paths, &mut picker, rx);
            }
            Err(e) => platform::tell(HWND::default(), &format!("创建窗口失败：{e}")),
        }
        CoUninitialize();
    }
}

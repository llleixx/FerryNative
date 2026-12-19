use crate::{
    backend::{self, Cmd, Connection, Reply},
    pb, platform,
    share_types::{label, Selection, Target, MAX_BYTES, MAX_ITEMS, SNAPSHOT},
    view::can_send,
};
use std::{fs, io::Read, path::Path, time::Duration};
use tokio::time::{sleep, timeout};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

fn targets(devices: &[pb::Device]) -> Vec<Target> {
    let mut peers: Vec<_> = devices
        .iter()
        .filter(|d| can_send(d) && !d.id.is_empty())
        .map(|d| Target {
            id: d.id.clone(),
            name: label(&d.name),
            relay: d.connection == 3,
        })
        .collect();
    peers.sort_by_key(|d| (d.name.to_lowercase(), d.id.clone()));
    let mut names = std::collections::HashMap::new();
    for d in &peers {
        *names.entry(d.name.to_lowercase()).or_insert(0) += 1;
    }
    for d in &mut peers {
        if d.name.is_empty() || names[&d.name.to_lowercase()] > 1 {
            d.name = format!(
                "{} · {}",
                d.name.chars().take(34).collect::<String>(),
                d.id.chars().take(10).collect::<String>()
            );
        }
    }
    peers
}

// Only the managed UI writes this snapshot. No paths, credentials or clipboard
// contents are exposed to the Explorer process.
pub fn update(devices: &[pb::Device]) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let dst = exe.with_file_name(SNAPSHOT);
    let tmp = exe.with_file_name("FerryNative.devices.tmp");
    let Ok(data) = serde_json::to_vec(&targets(devices)) else {
        return;
    };
    if fs::read(&dst).ok().as_ref() == Some(&data) {
        return;
    }
    if fs::write(&tmp, data).is_ok() {
        let _ = fs::rename(&tmp, &dst);
    }
}
fn parse(reader: impl Read) -> Result<Selection, &'static str> {
    let invalid = "文件列表无效，请重新选择。";
    let mut data = Vec::new();
    reader
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| invalid)?;
    if data.len() > MAX_BYTES {
        return Err(invalid);
    }
    let s: Selection = serde_json::from_slice(&data).map_err(|_| invalid)?;
    if s.paths.is_empty()
        || s.paths.len() > MAX_ITEMS
        || s.paths
            .iter()
            .any(|p| !Path::new(p).is_absolute() || p.contains('\0'))
    {
        return Err(invalid);
    }
    Ok(s)
}

fn pick(peers: &[Target]) -> windows::core::Result<Option<Target>> {
    unsafe {
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("FerryNative"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?;
        let result = (|| {
            let menu = CreatePopupMenu()?;
            let result = (|| {
                for (i, p) in peers.iter().enumerate() {
                    AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(p.title()))?;
                }
                let mut pos = POINT::default();
                GetCursorPos(&mut pos)?;
                let _ = SetForegroundWindow(owner);
                let id = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                    pos.x,
                    pos.y,
                    0,
                    owner,
                    None,
                )
                .0;
                Ok(peers.get(id.wrapping_sub(1) as usize).cloned())
            })();
            let _ = DestroyMenu(menu);
            result
        })();
        let _ = DestroyWindow(owner);
        result
    }
}
fn current<'a>(peers: &'a [Target], chosen: &Target) -> Result<&'a Target, &'static str> {
    peers
        .iter()
        .find(|p| p.id == chosen.id && p.name == chosen.name)
        .ok_or("设备已离线、已更名或已关闭接收，请重新选择。")
}
async fn online(c: &mut Connection) -> Result<Vec<Target>, &'static str> {
    let result = timeout(Duration::from_secs(4), c.request(Cmd::Home))
        .await
        .map_err(|_| "获取设备列表超时")?
        .map_err(backend::explain)?;
    let Reply::Home(_, devices, _) = result else {
        return Err("无法获取设备列表");
    };
    Ok(targets(&devices.peers))
}
async fn run(s: Selection) -> Result<(), &'static str> {
    let mut conn = match Connection::connect().await {
        Ok(c) => c,
        Err(_) => {
            crate::startup::ensure_background()?;
            Connection::connect()
                .await
                .map_err(|_| "后台尚未就绪，请稍后再试。")?
        }
    };
    let mut peers = online(&mut conn).await?;
    if peers.is_empty() && s.target.is_none() {
        for _ in 0..8 {
            sleep(Duration::from_millis(350)).await;
            peers = online(&mut conn).await?;
            if !peers.is_empty() {
                break;
            }
        }
    }
    let chosen = match s.target {
        Some(t) => t,
        None => {
            if peers.is_empty() {
                return Err("暂无可接收文件的在线设备，请检查配对和接收设置。");
            }
            let Some(t) = pick(&peers).map_err(|_| "无法打开设备菜单")? else {
                return Ok(());
            };
            peers = online(&mut conn).await?;
            t
        }
    };
    let live = current(&peers, &chosen)?;
    let relay = live.relay;
    if relay
        && !platform::confirm(
            HWND::default(),
            &format!(
                "通过中转发送 {} 项给 {}？\n\n将消耗中转流量，文件夹包含其全部内容。",
                s.paths.len(),
                live.name
            ),
        )
    {
        return Ok(());
    }
    // Never retry a send on timeout: the server may already have accepted it.
    timeout(
        Duration::from_secs(15),
        conn.request(Cmd::Send(chosen.id, s.paths, relay)),
    )
    .await
    .map_err(|_| "发送请求超时，请先查看传输记录，避免重复发送。")?
    .map_err(backend::explain)?;
    Ok(())
}
pub fn invoke() -> Result<(), &'static str> {
    let selection = parse(std::io::stdin().lock())?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "无法启动发送任务")?
        .block_on(run(selection))
}

pub const NOTICE_TIMER: usize = 18;
fn notification(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: NOTICE_TIMER as u32,
        ..Default::default()
    }
}
pub unsafe fn clear_notice(hwnd: HWND) {
    let _ = KillTimer(hwnd, NOTICE_TIMER);
    let _ = Shell_NotifyIconW(NIM_DELETE, &notification(hwnd));
}
pub unsafe fn notify(hwnd: HWND, title: &str, text: &str) {
    let mut data = notification(hwnd);
    data.uFlags = NIF_INFO | NIF_ICON;
    data.hIcon = LoadIconW(
        GetModuleHandleW(None).unwrap_or_default(),
        windows::core::PCWSTR(1 as _),
    )
    .unwrap_or_default();
    data.dwInfoFlags = NIIF_INFO;
    for (to, ch) in data.szInfoTitle[..63].iter_mut().zip(title.encode_utf16()) {
        *to = ch
    }
    for (to, ch) in data.szInfo[..255].iter_mut().zip(text.encode_utf16()) {
        *to = ch
    }
    if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
    }
    let _ = SetTimer(hwnd, NOTICE_TIMER, 10000, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn peer(id: &str) -> pb::Device {
        pb::Device {
            id: id.into(),
            name: "电脑".into(),
            online: true,
            receives_files: true,
            features_known: true,
            connection: 2,
            ..Default::default()
        }
    }
    #[test]
    fn restrict_and_revalidate() {
        let mut peers = [
            peer("a"),
            peer("b"),
            peer("c"),
            peer("d"),
            peer("e"),
            peer("f"),
        ];
        peers[2].online = false;
        peers[3].pairing_session = "pending".into();
        peers[4].receive_disabled = true;
        peers[5].receives_files = false;
        let visible = targets(&peers);
        assert_eq!(visible.len(), 2);
        assert_ne!(visible[0].title(), visible[1].title());
        peers[0].connection = 3;
        let live = targets(&peers);
        assert!(current(&live, &visible[0]).unwrap().relay);
        peers[0].online = false;
        assert!(current(&targets(&peers), &visible[0]).is_err());
    }
    #[test]
    fn selection_validation() {
        let mut s = Selection {
            target: None,
            paths: vec![r"C:\文件夹\a b.txt".into(), r"C:\图片".into()],
        };
        let read = |v: &Selection| parse(serde_json::to_vec(v).unwrap().as_slice());
        assert_eq!(read(&s).unwrap().paths, s.paths);
        s.paths.push("relative.txt".into());
        assert!(read(&s).is_err());
        s.paths.clear();
        assert!(read(&s).is_err());
        assert!(parse(&vec![0u8; MAX_BYTES + 1][..]).is_err());
    }
}

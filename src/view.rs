use crate::{backend::Field, draw::*, App};
pub const HISTORY: usize = 0;
pub const FAV: usize = 1;
pub const SEND: usize = 2;
pub const TASKS: usize = 3;
pub const DEVICES: usize = 4;
pub const SETTINGS: usize = 5;
pub const SERVICE: usize = 6;
const PAGES: [&str; 7] = [
    "复制记录",
    "收藏夹",
    "发送文件",
    "传输记录",
    "我的设备",
    "同步设置",
    "启动与服务",
];
#[derive(Clone)]
pub enum Action {
    Go(usize),
    Refresh,
    AutoStart,
    Record,
    ResetKey,
    Mode(i32),
    SaveServer,
    Use(usize),
    Star(usize),
    Choose,
    Clear,
    Target(String),
    Send,
    Change(Field),
    Generate,
    Join,
    Retry(usize),
    Cancel(usize),
    Next(i32),
    Exit,
    FilterBy(crate::backend::Filter),
    Preview,
    Focus,
    Close,
    Flip,
}
#[derive(Default)]
pub struct View {
    pub screen: Screen,
    pub hits: Vec<(Area, Action)>,
}
pub fn brief(s: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    for c in s.chars() {
        n += if c.is_ascii() { 1 } else { 2 };
        if n > limit {
            out.push('…');
            break;
        }
        out.push(if c.is_control() { ' ' } else { c })
    }
    out
}
pub fn filename(path: &str) -> &str {
    std::path::Path::new(path)
        .file_name()
        .and_then(|x| x.to_str())
        .unwrap_or(path)
}
pub fn bytes(n: i64) -> String {
    if n >= 1 << 30 {
        format!("{:.1} GiB", n as f64 / 1073741824.)
    } else if n >= 1 << 20 {
        format!("{:.1} MiB", n as f64 / 1048576.)
    } else if n >= 1024 {
        format!("{} KiB", n / 1024)
    } else {
        format!("{n} B")
    }
}
pub fn route(d: &crate::pb::Device) -> &'static str {
    if !d.online {
        "离线"
    } else {
        match d.connection {
            2 => "直连",
            3 => "中转",
            _ => "在线",
        }
    }
}
pub fn can_send(d: &crate::pb::Device) -> bool {
    d.online
        && d.pairing_session.is_empty()
        && !d.receive_disabled
        && (!d.features_known || d.receives_files)
}
pub fn task_name(s: &str) -> &str {
    match s {
        "active" => "传输中",
        "queued" => "排队中",
        "scanning" => "统计中",
        "waiting" => "等待连接",
        "paused" => "暂停",
        "interrupted" => "已中断",
        "done" => "完成",
        "failed" => "失败",
        "cancelled" => "已取消",
        "declined" => "被拒绝",
        "expired" => "过期",
        _ => s,
    }
}
impl View {
    fn button(&mut self, a: Area, name: &str, primary: bool, action: Action) {
        self.screen.fill(a, 5, if primary { BRAND } else { SOFT });
        self.screen
            .center(a, name, 13, if primary { WHITE } else { INK });
        self.hits.push((a, action));
    }
    fn placeholder(&mut self, y: i32, title: &str, subtitle: &str) {
        self.screen.fill(Area(214, y, 614, 134), 12, WHITE);
        self.screen
            .center(Area(226, y + 28, 590, 34), title, -17, INK);
        self.screen
            .center(Area(226, y + 63, 590, 34), subtitle, 13, MUTED);
    }
    fn history(&mut self, app: &App) {
        use crate::picker::*;
        let f = &mut self.screen;
        f.fill(Area(214, 86, 614, 40), 5, 0xe2e2e5);
        f.fill(Area(215, 87, 612, 38), 4, WHITE);
        f.icon(Area(222, 86, 30, 40), '\u{e721}', 15, MUTED);
        self.hits.push((Area(214, 86, 614, 40), Action::Focus));
        for (i, r) in app
            .rows
            .iter()
            .enumerate()
            .skip(app.offset)
            .take(app.capacity())
        {
            let y = 137 + 41 * (i - app.offset) as i32;
            let a = Area(214, y, 614, 39);
            if i == app.selected {
                f.fill(a, 5, 0xeaf2fd);
            }
            f.icon(Area(219, y, 32, 39), glyph(r), 15, MUTED);
            let origin = if !r.via_name.is_empty() {
                &r.via_name
            } else if r.outgoing {
                "本机"
            } else {
                &r.origin_device_name
            };
            f.text(Area(258, y, 333, 39), brief(&label(r), 46), 14, INK);
            f.right(Area(598, y, 98, 39), brief(origin, 14), 12, MUTED);
            f.right(Area(698, y, 83, 39), stamp(r), 12, MUTED);
            let star = r.favorite || r.favorited;
            let b = Area(789, y, 36, 39);
            f.icon(
                b,
                if star { '\u{e735}' } else { '\u{e734}' },
                15,
                if star { BRAND } else { 0x919198 },
            );
            self.hits.push((b, Action::Star(i)));
            self.hits.push((a, Action::Use(i)));
        }
        if app.rows.is_empty() {
            f.center(Area(214, 246, 614, 100), empty(app), 14, MUTED);
        }
    }
    fn send(&mut self, app: &App) {
        self.screen.fill(Area(214, 93, 614, 98), 12, 0xf6f6f7);
        self.screen.text(
            Area(234, 107, 405, 33),
            if app.paths.is_empty() {
                "把文件或文件夹拖到这里".into()
            } else {
                brief(filename(&app.paths[0]), 44)
            },
            -17,
            INK,
        );
        self.screen.text(
            Area(234, 145, 390, 25),
            if app.paths.is_empty() {
                "可多选，确认后发送".to_owned()
            } else {
                format!("已选 {} 项   ·   点击发送前可重新选择", app.paths.len())
            },
            13,
            MUTED,
        );
        self.button(Area(686, 118, 120, 42), "选择文件", true, Action::Choose);
        self.screen
            .text(Area(216, 195, 420, 43), "接收设备", -16, INK);
        if !app.paths.is_empty() {
            self.button(Area(734, 201, 92, 30), "清空选择", false, Action::Clear)
        }
        if app.peers.is_empty() {
            self.placeholder(
                245,
                "还没有配对设备",
                "在两台电脑上打开隔空贴，使用配对码建立连接。",
            );
            self.button(
                Area(456, 395, 130, 39),
                "添加设备",
                true,
                Action::Go(DEVICES),
            );
        } else {
            self.peer_rows(app, 241, true);
            if !app.paths.is_empty() && app.peers.iter().any(|p| p.id == app.target && can_send(p))
            {
                self.button(Area(662, 467, 166, 40), "确认并发送", true, Action::Send);
            } else {
                self.screen.text(
                    Area(215, 467, 606, 40),
                    "选择文件和一台在线设备后即可发送。",
                    13,
                    MUTED,
                )
            }
        }
    }
    fn peer_rows(&mut self, app: &App, y: i32, sending: bool) {
        for (n, p) in app
            .peers
            .iter()
            .enumerate()
            .skip(app.offset)
            .take(app.capacity())
        {
            let top = y + ((n - app.offset) * 54) as i32;
            let a = Area(214, top, 614, 49);
            let picked = sending && p.id == app.target;
            self.screen.fill(a, 7, if picked { SOFT } else { WHITE });
            self.screen.fill(
                Area(230, top + 20, 9, 9),
                5,
                if p.online { TEAL } else { 0xb3bfd1 },
            );
            self.screen
                .text(Area(255, top, 275, 49), brief(&p.name, 30), -14, INK);
            self.screen.text(
                Area(532, top, 162, 49),
                format!("{}  ·  {}", p.platform, route(p)),
                13,
                MUTED,
            );
            if sending {
                let available = can_send(p);
                self.screen.center(
                    Area(703, top, 112, 49),
                    if !available {
                        "不可发送"
                    } else if picked {
                        "已选中"
                    } else {
                        "选择"
                    },
                    13,
                    if available { BRAND } else { MUTED },
                );
                if available {
                    self.hits.push((a, Action::Target(p.id.clone())))
                }
            } else {
                let field = Field::Peer(p.id.clone());
                let on = field.value(&app.cfg);
                self.button(
                    Area(700, top + 8, 115, 33),
                    if on { "暂停同步" } else { "恢复同步" },
                    false,
                    Action::Change(field),
                );
            }
        }
    }
    fn devices(&mut self, app: &App) {
        self.screen.fill(Area(214, 92, 614, 112), 10, WHITE);
        self.screen.text(
            Area(230, 101, 344, 28),
            if app.code.is_empty() {
                "用另一台电脑的配对码连接".into()
            } else {
                format!("本机配对码   {}", app.code)
            },
            -15,
            INK,
        );
        self.screen.fill(Area(230, 140, 338, 39), 6, 0xebeff5);
        self.screen.fill(Area(231, 141, 336, 37), 6, WHITE);
        self.button(Area(582, 140, 76, 39), "连接", true, Action::Join);
        self.button(
            Area(677, 140, 132, 39),
            "生成配对码",
            false,
            Action::Generate,
        );
        self.screen
            .text(Area(215, 210, 600, 35), "已配对设备", -14, INK);
        if app.peers.is_empty() {
            self.placeholder(
                256,
                "暂无配对设备",
                "生成配对码后，请在另一端输入，并在两端核对指纹。",
            )
        }
        self.peer_rows(app, 248, false);
    }
    fn toggle(&mut self, x: i32, y: i32, on: bool, action: Action) {
        self.screen
            .fill(Area(x, y, 40, 22), 11, if on { BRAND } else { 0xc3c4c8 });
        self.screen
            .fill(Area(x + if on { 21 } else { 3 }, y + 3, 16, 16), 8, WHITE);
        self.hits.push((Area(x - 8, y - 6, 56, 34), action));
    }
    fn service(&mut self, app: &App) {
        use Action::*;
        let c = &app.cfg;
        self.screen
            .text(Area(214, 70, 150, 34), "登录时启动", 14, INK);
        self.screen.text(
            Area(354, 70, 417, 34),
            if app.original_start {
                "原版已设置自启，请先在原版关闭"
            } else {
                "仅在当前账户登录时后台运行"
            },
            13,
            MUTED,
        );
        self.toggle(783, 76, app.autostart, AutoStart);
        self.screen
            .text(Area(214, 111, 148, 34), "快捷粘贴", 14, INK);
        let label = if app.recording {
            "按下组合键…".to_string()
        } else if app.bound.is_none() && !c.quick_paste_disabled {
            let wanted = crate::prefs::Binding::parse(&c.quick_paste_hotkey)
                .map(|x| x.label())
                .unwrap_or_default();
            format!("{}  {}", wanted, app.hotkey)
        } else {
            app.hotkey.clone()
        };
        self.screen.text(Area(354, 111, 245, 34), label, 13, INK);
        if !c.quick_paste_disabled {
            self.button(
                Area(599, 113, 68, 30),
                if app.recording { "取消" } else { "修改" },
                false,
                Record,
            );
            self.button(Area(675, 113, 87, 30), "恢复默认", false, ResetKey);
        }
        self.toggle(783, 117, !c.quick_paste_disabled, Change(Field::Quick));
        self.screen.text(Area(214, 152, 146, 34), "仅复制", 14, INK);
        self.screen
            .text(Area(354, 152, 392, 34), "选中记录后不自动粘贴", 13, MUTED);
        self.toggle(783, 158, c.quick_paste_copy_only, Change(Field::CopyOnly));
        self.screen.fill(Area(214, 200, 614, 1), 0, 0xe8e8eb);
        self.screen
            .text(Area(214, 211, 163, 36), "连接方式", -16, INK);
        let state = match c.service_mode {
            2 => "官方服务",
            3 => "自建服务",
            _ => "仅局域网",
        };
        let status = if !app.online {
            "后台未连接"
        } else if app.status.signaling_connected {
            "信令已连接"
        } else if c.service_mode > 1 {
            "信令未连接"
        } else if app.status.lan_enabled {
            "发现已开启"
        } else {
            "发现已关闭"
        };
        self.screen.right(
            Area(408, 211, 415, 36),
            format!("当前  {state}   ·   {status}"),
            13,
            MUTED,
        );
        for (i, label) in ["仅局域网", "官方服务", "自建服务"].into_iter().enumerate() {
            let id = i as i32 + 1;
            self.button(
                Area(214 + i as i32 * 129, 254, 119, 34),
                label,
                app.mode == id,
                Mode(id),
            );
        }
        self.button(Area(713, 254, 110, 34), "保存连接", true, SaveServer);
        if app.mode == 3 {
            self.screen.text(
                Area(214, 297, 605, 29),
                "信令地址    两端使用同一服务器，公网建议使用 wss://",
                13,
                MUTED,
            );
            self.screen.fill(Area(214, 330, 609, 39), 5, 0xdfdfe3);
            self.screen.fill(Area(215, 331, 607, 37), 4, WHITE);
            self.hits.push((Area(214, 330, 609, 39), Focus));
        } else {
            self.screen.text(
                Area(214, 300, 608, 38),
                if app.mode == 2 {
                    "通过 PasteFerry 官方服务协助直连，必要时使用加密中转。"
                } else {
                    "在同一网络发现设备并直连，不使用跨网信令服务。"
                },
                13,
                MUTED,
            );
        }
        self.screen
            .text(Area(214, 385, 430, 34), "局域网发现", 14, INK);
        self.toggle(783, 391, !c.lan_disabled, Change(Field::Lan));
        self.screen.text(
            Area(214, 427, 520, 34),
            "仅使用自建 STUN 探测网络出口",
            14,
            INK,
        );
        self.toggle(783, 433, c.only_own_stun, Change(Field::Stun));
        self.screen.text(
            Area(214, 477, 608, 30),
            format!(
                "FerryNative {}     ·     PasteFerry 核心 {}",
                env!("CARGO_PKG_VERSION"),
                app.status.version
            ),
            12,
            MUTED,
        );
    }
    fn settings(&mut self, app: &App) {
        for (i, (name, desc, key)) in [
            (
                "实时同步",
                "与启用同步的配对设备共享新复制的内容",
                Field::Auto,
            ),
            ("纯文本", "文字、链接与代码", Field::Text),
            ("带格式文本", "保留网页与文档格式", Field::Rich),
            ("图片与截图", "同步复制的图像内容", Field::Image),
            (
                "文件与文件夹",
                "关闭后仍可从「发送文件」主动发送",
                Field::Files,
            ),
            (
                "允许接收文件",
                "接收已配对设备主动发送的文件",
                Field::Receive,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 94 + 60 * i as i32;
            self.screen.fill(Area(214, y, 614, 54), 8, WHITE);
            self.screen.text(Area(230, y, 154, 54), name, -14, INK);
            self.screen.text(Area(374, y, 349, 54), desc, 13, MUTED);
            let on = key.value(&app.cfg);
            let a = Area(751, y + 14, 49, 26);
            self.screen.fill(a, 13, if on { BRAND } else { 0xbbc6d5 });
            self.screen.fill(
                Area(if on { 777 } else { 755 }, y + 4 + 14, 18, 18),
                9,
                WHITE,
            );
            self.hits.push((Area(728, y, 90, 54), Action::Change(key)));
        }
        self.screen.text(
            Area(215, 462, 614, 26),
            format!(
                "快捷粘贴    {}       ·       Go 服务    {}",
                app.hotkey, app.status.version
            ),
            13,
            MUTED,
        );
        self.screen.text(
            Area(215, 487, 610, 24),
            if app.cfg.receive_dir.is_empty() {
                "接收目录    系统下载文件夹".to_owned()
            } else {
                format!("接收目录    {}", app.cfg.receive_dir)
            },
            13,
            MUTED,
        );
    }
    fn tasks(&mut self, app: &App) {
        if app.tasks.is_empty() {
            self.placeholder(
                143,
                "暂无传输记录",
                "选中文件和接收设备后，进度会显示在这里。",
            )
        }
        for (i, t) in app
            .tasks
            .iter()
            .enumerate()
            .skip(app.offset)
            .take(app.capacity())
        {
            let y = 96 + (i - app.offset) as i32 * 69;
            self.screen.fill(Area(214, y, 614, 63), 8, WHITE);
            let name = t.items.first().map(|v| v.name.as_str()).unwrap_or("文件");
            self.screen.text(
                Area(230, y + 4, 455, 26),
                format!("{}   ·   {}", brief(name, 29), brief(&t.device_name, 19)),
                -14,
                INK,
            );
            self.screen.text(
                Area(230, y + 30, 485, 24),
                format!(
                    "{}   {}   ·   {} / {}   ·   {}  {}",
                    if t.direction == 1 { "发送" } else { "接收" },
                    task_name(&t.status),
                    bytes(t.done_bytes),
                    bytes(t.total_bytes),
                    if t.relayed { "中转" } else { "直连" },
                    t.error
                ),
                12,
                MUTED,
            );
            if t.total_bytes > 0 {
                self.screen.fill(
                    Area(
                        226,
                        y + 59,
                        (590. * (t.done_bytes as f64 / t.total_bytes as f64).clamp(0., 1.)) as i32,
                        3,
                    ),
                    1,
                    TEAL,
                )
            }
            let a = Area(729, y + 14, 83, 34);
            if t.direction == 1 && matches!(t.status.as_str(), "paused" | "interrupted" | "failed")
            {
                self.button(a, "重试", false, Action::Retry(i))
            } else if matches!(
                t.status.as_str(),
                "active" | "waiting" | "queued" | "scanning"
            ) {
                self.button(a, "取消", false, Action::Cancel(i))
            }
        }
    }
    pub fn paint(mut self, app: &App) -> Vec<(Area, Action)> {
        if app.quick {
            self.picker(app)
        } else {
            let f = &mut self.screen;
            f.fill(Area(0, 0, 182, 568), 0, NAV);
            f.fill(Area(181, 0, 1, 568), 0, 0xe9e9eb);
            f.text(Area(24, 16, 144, 42), "FerryNative", -17, INK);
            for (idx, page) in PAGES.iter().enumerate() {
                let a = Area(10, 78 + idx as i32 * 43, 162, 38);
                let selected = app.page == idx;
                if selected {
                    f.fill(a, 5, 0xe6e6e9);
                    f.fill(Area(10, a.1 + 11, 3, 16), 2, BRAND);
                }
                let icon = [
                    '\u{e81c}', '\u{e734}', '\u{e724}', '\u{e8ab}', '\u{e772}', '\u{e713}',
                    '\u{e774}',
                ][idx];
                f.icon(
                    Area(18, a.1, 32, 38),
                    icon,
                    16,
                    if selected { BRAND } else { MUTED },
                );
                f.text(
                    Area(57, a.1, 110, 38),
                    *page,
                    if selected { -14 } else { 14 },
                    INK,
                );
                self.hits.push((a, Action::Go(idx)));
            }
            f.fill(Area(20, 445, 142, 1), 0, 0xe3e3e6);
            f.text(Area(23, 458, 148, 25), "快捷粘贴", 12, MUTED);
            f.text(Area(23, 481, 150, 26), &app.hotkey, 14, INK);
            let exit = Area(21, 520, 145, 32);
            f.icon(Area(21, 520, 20, 32), '\u{e7e8}', 14, MUTED);
            f.text(
                Area(50, 520, 114, 32),
                if app.managed {
                    "隐藏到托盘"
                } else {
                    "退出前端"
                },
                13,
                MUTED,
            );
            self.hits.push((exit, Action::Exit));
            f.text(Area(214, 15, 340, 45), PAGES[app.page], -21, INK);
            let connected = app.online;
            let state = if connected {
                format!(
                    "{} 台在线   ·   {}",
                    app.status.peers_online,
                    if app.status.signaling_connected {
                        "跨网"
                    } else if app.status.lan_enabled {
                        "局域网"
                    } else {
                        "仅本机"
                    }
                )
            } else {
                "服务未连接".into()
            };
            f.right(Area(568, 19, 215, 38), state, 13, MUTED);
            let refresh = Area(790, 19, 38, 38);
            f.icon(refresh, '\u{e72c}', 15, MUTED);
            self.hits.push((refresh, Action::Refresh));
            match app.page {
                SEND => self.send(app),
                DEVICES => self.devices(app),
                SETTINGS => self.settings(app),
                SERVICE => self.service(app),
                TASKS => self.tasks(app),
                _ => self.history(app),
            }
            self.screen.fill(Area(214, 518, 614, 1), 0, 0xe9e9eb);
            let len = app.len();
            let tip = if !app.online {
                "等待 PasteFerry 后台服务，连接后自动刷新"
            } else if !app.note.is_empty() {
                &app.note
            } else if app.page <= FAV {
                "↑ ↓ 选择    ·    Enter 复制    ·    Ctrl+F 搜索"
            } else {
                ""
            };
            self.screen.text(Area(215, 523, 425, 38), tip, 12, MUTED);
            if len > app.capacity() {
                self.screen.center(
                    Area(644, 523, 96, 38),
                    format!(
                        "{}–{} / {}",
                        app.offset + 1,
                        (app.offset + app.capacity()).min(len),
                        len
                    ),
                    12,
                    MUTED,
                );
                self.button(Area(742, 527, 38, 30), "‹", false, Action::Next(-1));
                self.button(Area(790, 527, 38, 30), "›", false, Action::Next(1))
            }
        }
        self.screen.publish(app.h);
        self.hits
    }
}

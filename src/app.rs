use super::*;
use backend::{Cmd, Filter, Reply};
use platform::*;
use prefs::{Binding, Preference};
use view::*;
use windows::Win32::{Graphics::Gdi::*, UI::HiDpi::*};

pub struct App {
    pub h: HWND,
    edit: HWND,
    font: HFONT,
    tx: tokio::sync::mpsc::UnboundedSender<(bool, Cmd)>,
    pub filter: Filter,
    pub preview: bool,
    pub preview_id: String,
    pub image_path: Option<String>,
    pub hover: Option<usize>,
    pub searching: bool,
    hits: Vec<(draw::Area, Action)>,
    pub page: usize,
    pub offset: usize,
    pub selected: usize,
    pub query: String,
    pub note: String,
    pub quick: bool,
    pub hotkey: String,
    pub recording: bool,
    pub autostart: bool,
    pub original_start: bool,
    pub bound: Option<Binding>,
    pub mode: i32,
    editing: bool,
    previous: HWND,
    paste_into: Option<HWND>,
    pending: bool,
    apply_token: u64,
    last_mouse: Option<isize>,
    pub status: pb::Status,
    pub cfg: Box<pb::Config>,
    pub rows: Vec<pb::ClipRecord>,
    pub peers: Vec<pb::Device>,
    pub tasks: Vec<pb::Transfer>,
    pub online: bool,
    pub target: String,
    pub paths: Vec<String>,
    pub code: String,
    expires: i64,
    pending_pair: Option<pb::Device>,
    render_errors: u8,
    sending: bool,
    pub managed: bool,
    fingerprint: String,
    last_session: String,
}
impl App {
    pub unsafe fn new(
        h: HWND,
        edit: HWND,
        managed: bool,
        quick: bool,
        tx: tokio::sync::mpsc::UnboundedSender<(bool, Cmd)>,
    ) -> Self {
        Self {
            h,
            edit,
            font: if edit.0.is_null() {
                HFONT::default()
            } else {
                font(edit, GetDpiForWindow(h), quick)
            },
            tx,
            filter: Filter::All,
            preview: false,
            preview_id: String::new(),
            image_path: None,
            hover: None,
            searching: false,
            hits: vec![],
            page: HISTORY,
            offset: 0,
            selected: 0,
            query: String::new(),
            note: String::new(),
            quick,
            hotkey: "等待连接".into(),
            recording: false,
            autostart: false,
            original_start: false,
            bound: None,
            mode: 1,
            editing: false,
            previous: HWND::default(),
            paste_into: None,
            pending: false,
            apply_token: 0,
            last_mouse: None,
            status: Default::default(),
            cfg: Default::default(),
            rows: vec![],
            peers: vec![],
            tasks: vec![],
            online: false,
            target: String::new(),
            paths: vec![],
            code: String::new(),
            expires: 0,
            pending_pair: None,
            render_errors: 0,
            sending: false,
            managed,
            fingerprint: String::new(),
            last_session: String::new(),
        }
    }
    pub fn capacity(&self) -> usize {
        if self.quick {
            9
        } else {
            match self.page {
                SEND => 4,
                DEVICES => 5,
                HISTORY | FAV => 9,
                _ => 6,
            }
        }
    }
    pub fn len(&self) -> usize {
        match self.page {
            HISTORY | FAV => self.rows.len(),
            SEND | DEVICES => self.peers.len(),
            TASKS => self.tasks.len(),
            _ => 0,
        }
    }
    pub fn fav(&self) -> bool {
        self.page == FAV
    }
    fn issue(&self, c: Cmd) {
        if self.online {
            let _ = self.tx.send((self.quick, c));
        }
    }
    fn read(&self) {
        if self.page <= FAV {
            self.issue(Cmd::Read(self.query.clone(), self.filter))
        } else if self.page == TASKS {
            self.issue(Cmd::Transfers)
        }
    }
    unsafe fn redraw(&mut self) {
        if !IsWindowVisible(self.h).as_bool() {
            return;
        }
        self.offset = self.offset.min(self.len().saturating_sub(self.capacity()));
        self.selected = self.selected.min(self.len().saturating_sub(1));
        if self.quick {
            let image = self
                .rows
                .get(self.selected)
                .filter(|r| self.preview && r.status == 1 && (r.kind == 3 || r.image_count > 0));
            let id = image.map(|r| r.id.as_str()).unwrap_or("");
            if self.preview_id != id {
                self.preview_id = id.to_owned();
                self.image_path = None;
                if !id.is_empty() {
                    self.issue(Cmd::Preview(id.to_owned()));
                }
            }
        }
        self.hits = View::default().paint(self);
        invalidate(self.h);
    }
    unsafe fn edit_layout(&self, reset: bool) {
        let d = GetDpiForWindow(self.h);
        let (r, hint) = if self.quick {
            (draw::Area(36, 14, 480, 22), "搜索")
        } else if self.page <= FAV {
            (draw::Area(256, 96, 558, 24), "输入文字或文件名")
        } else if self.page == SERVICE && self.mode == 3 {
            (draw::Area(229, 339, 577, 22), "wss://example.org/signal")
        } else if self.page == DEVICES {
            (
                draw::Area(240, 149, 317, 24),
                "配对码   可选：空格后填对方 IP",
            )
        } else {
            let _ = ShowWindow(self.edit, SW_HIDE);
            let _ = SetFocus(self.h);
            return;
        };
        bare_edit(self.edit, r, hint, d, reset);
        if reset && self.page == SERVICE {
            let value: Vec<u16> = self
                .cfg
                .custom_signaling_url
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let _ = SetWindowTextW(self.edit, windows::core::PCWSTR(value.as_ptr()));
        }
    }
    unsafe fn go(&mut self, page: usize) {
        self.recording = false;
        self.editing = false;
        if page == SERVICE {
            self.mode = self.cfg.service_mode.max(1);
            self.autostart = startup::enabled();
            self.original_start = startup::original_enabled();
        }
        self.page = page;
        self.filter = if page == FAV {
            Filter::Favorites
        } else {
            Filter::All
        };
        self.offset = 0;
        self.selected = 0;
        self.query.clear();
        self.rows.clear();
        self.note.clear();
        self.edit_layout(true);
        self.read();
        self.redraw();
    }
    unsafe fn main_window(&mut self, page: usize) {
        debug_assert!(!self.quick);
        layout(self.h);
        let _ = ShowWindow(self.h, SW_RESTORE);
        let _ = SetForegroundWindow(self.h);
        self.go(page);
        self.issue(Cmd::Home)
    }
    unsafe fn pop(&mut self) {
        debug_assert!(self.quick);
        if IsWindowVisible(self.h).as_bool() {
            self.dismiss(true);
            return;
        }
        self.previous = GetForegroundWindow();
        self.last_mouse = None;
        self.hover = None;
        self.note.clear();
        self.page = HISTORY;
        self.filter = Filter::All;
        self.offset = 0;
        self.selected = 0;
        self.searching = self.online;
        place_picker(self.h, self.preview);
        self.hits = View::default().paint(self);
        let _ = ShowWindow(self.h, SW_SHOW);
        let _ = SetForegroundWindow(self.h);
        self.edit_layout(true);
        self.read();
        self.redraw();
    }
    unsafe fn hide(&mut self) {
        self.recording = false;
        let _ = ShowWindow(self.h, SW_HIDE);
        self.pending = false;
        self.paste_into = None;
        self.rows.clear();
        self.tasks.clear();
        self.query.clear();
        self.hits.clear();
        self.image_path = None;
        self.preview_id.clear();
        let _ = KillTimer(self.h, 8);
        let _ = KillTimer(self.h, 10);
        let _ = SetWindowTextW(self.edit, windows::core::w!(""));
        draw::release(self.h);
    }
    unsafe fn dismiss(&mut self, restore: bool) {
        if !IsWindowVisible(self.h).as_bool() {
            return;
        }
        let target = std::mem::take(&mut self.previous);
        self.hide();
        if restore && !target.0.is_null() && IsWindow(target).as_bool() {
            let _ = SetForegroundWindow(target);
        }
    }
    unsafe fn set_filter(&mut self, filter: Filter) {
        if self.filter != filter {
            self.filter = filter;
            self.selected = 0;
            self.offset = 0;
            self.hover = None;
            self.note.clear();
            self.rows.clear();
            self.searching = self.online;
            let _ = KillTimer(self.h, 8);
            self.read();
        }
        let _ = SetFocus(self.edit);
    }
    unsafe fn move_by(&mut self, n: i32) {
        self.selected = self
            .selected
            .saturating_add_signed(n as isize)
            .min(self.len().saturating_sub(1));
        let cap = self.capacity();
        if self.selected < self.offset {
            self.offset = self.selected
        }
        if self.selected >= self.offset + cap {
            self.offset = self.selected + 1 - cap
        }
        self.redraw();
    }
    unsafe fn page_by(&mut self, n: i32) {
        self.offset = self
            .offset
            .saturating_add_signed(n as isize)
            .min(self.len().saturating_sub(self.capacity()));
        self.selected = self.offset;
        self.redraw()
    }
    unsafe fn stage(&mut self, paths: Vec<String>) {
        if paths.is_empty() || self.sending {
            return;
        }
        if self.page != SEND {
            self.go(SEND)
        }
        self.paths = paths;
        self.target.clear();
        self.note = "文件尚未发送".into();
    }
    unsafe fn apply(&mut self, i: usize, copy: bool) {
        if !self.online || self.pending {
            return;
        }
        if let Some(r) = self.rows.get(i) {
            match r.status {
                1 => {
                    self.pending = true;
                    self.paste_into = (self.quick
                        && !self.previous.0.is_null()
                        && !self.cfg.quick_paste_copy_only
                        && !copy)
                        .then_some(self.previous);
                    self.apply_token = self.apply_token.wrapping_add(1);
                    self.issue(Cmd::Apply(
                        r.id.clone(),
                        GetKeyState(VK_SHIFT.0 as i32) < 0,
                        self.apply_token,
                    ));
                }
                2 | 4 => {
                    if confirm(self.h, "向来源设备请求下载这条记录？") {
                        self.issue(Cmd::Fetch(r.id.clone()));
                    }
                }
                _ => self.note = "内容尚未就绪或已过期".into(),
            }
        }
    }
    unsafe fn update_binding(&mut self) {
        if self.quick {
            return;
        }
        let wanted =
            Binding::parse(&self.cfg.quick_paste_hotkey).filter(|_| !self.cfg.quick_paste_disabled);
        if self.bound.is_some() && wanted != self.bound {
            let _ = UnregisterHotKey(self.h, 1);
            self.bound = None;
        }
        self.hotkey = match wanted {
            None if self.cfg.quick_paste_disabled => "已关闭".into(),
            None => "格式错误".into(),
            Some(b) if self.bound == Some(b) || b.register(self.h, 1) => {
                self.bound = Some(b);
                b.label()
            }
            Some(_) => "已占用 · 请修改".into(),
        };
    }
    unsafe fn save_key(&mut self, key: Binding) {
        self.recording = false;
        if Some(key) != self.bound {
            if !key.register(self.h, 2) {
                self.note = "该组合键已被占用或由系统保留，请换一组".into();
                return;
            }
            let _ = UnregisterHotKey(self.h, 2);
        }
        self.note = "正在保存…".into();
        self.issue(Cmd::Save(Preference::Shortcut(key.encoded())));
    }
    unsafe fn action(&mut self, a: Action) {
        use Action::*;
        if !matches!(a, Record) {
            self.recording = false;
        }
        match a {
            AutoStart => {
                self.autostart = startup::enabled();
                let result = startup::set(!self.autostart);
                self.autostart = startup::enabled();
                self.original_start = startup::original_enabled();
                self.note = match result {
                    Ok(()) => {
                        if self.autostart {
                            "已开启登录自启"
                        } else {
                            "已关闭登录自启"
                        }
                    }
                    Err(msg) => msg,
                }
                .into();
            }
            Record => {
                self.recording = !self.recording;
                self.note = if self.recording {
                    "请按组合键，Esc 取消"
                } else {
                    ""
                }
                .into();
                let _ = SetFocus(self.h);
            }
            ResetKey => self.save_key(Binding::parse("").unwrap()),
            Mode(mode) => {
                self.editing = true;
                self.note.clear();
                if self.mode != mode {
                    self.mode = mode;
                    self.edit_layout(true);
                }
                if mode == 3 {
                    let _ = SetFocus(self.edit);
                }
            }
            SaveServer => {
                let address = if self.mode == 3 {
                    text(self.edit).trim().to_string()
                } else {
                    String::new()
                };
                if self.mode == 3 && !prefs::valid_server(&address) {
                    self.note = "请输入完整的 wss:// 或 ws:// 信令地址".into();
                } else {
                    let question=match self.mode{
                        2 if self.cfg.service_mode!=2=>Some("连接 PasteFerry 官方服务？\n\n服务会记录必要的接入信息。优先尝试直连，失败时可申请加密中转。已保存的自建地址会保留。"),
                        3 if address.to_ascii_lowercase().starts_with("ws://")=>Some("该地址使用未加密的 WebSocket 信令。请确认网络和服务器可信，公网建议使用 wss://。仍要连接吗？"),
                        3 if self.cfg.service_mode!=3 || self.cfg.custom_signaling_url!=address=>Some("连接此自建信令服务器？请确认它由你或可信的管理员维护。"),
                        _=>None,
                    };
                    if question.is_none_or(|q| confirm(self.h, q)) {
                        self.editing = false;
                        self.issue(Cmd::Save(Preference::Network {
                            mode: self.mode,
                            address,
                        }));
                        self.note = "正在保存…".into();
                    }
                }
            }
            FilterBy(tab) => self.set_filter(tab),
            Preview => {
                self.preview = !self.preview;
                place_picker(self.h, self.preview);
                let _ = SetFocus(self.edit);
            }
            Focus => {
                let _ = SetFocus(self.edit);
            }

            Go(p) => self.go(p),
            Flip => self.go(if self.fav() { HISTORY } else { FAV }),
            Close => {
                if self.quick {
                    self.dismiss(true)
                } else {
                    self.hide()
                }
            }
            Exit => {
                if self.managed {
                    self.hide()
                } else {
                    PostQuitMessage(0)
                }
            }
            Refresh => {
                self.issue(Cmd::Home);
                self.read();
                self.note.clear()
            }
            Next(n) => self.page_by(n * self.capacity() as i32),
            Use(i) => self.apply(i, GetKeyState(VK_CONTROL.0 as i32) < 0),
            Star(i) => {
                if let Some(r) = self.rows.get(i) {
                    self.issue(Cmd::Favorite(r.id.clone(), !(r.favorite || r.favorited)))
                }
            }
            Choose => {
                let picked = files(self.h);
                self.stage(picked)
            }
            Clear => {
                if !self.sending {
                    self.paths.clear();
                    self.target.clear();
                    self.note.clear()
                }
            }
            Target(id) => {
                if !self.sending {
                    self.target = id
                }
            }
            Send => {
                if !self.sending && !self.paths.is_empty() {
                    if let Some(d) = self
                        .peers
                        .iter()
                        .find(|p| p.id == self.target && can_send(p))
                    {
                        let mut msg = format!("发送给 {}（{}）？\n\n", d.name, route(d));
                        for file in self.paths.iter().take(8) {
                            msg.push_str(&format!("{}\n", file));
                        }
                        msg.push_str(&format!(
                            "\n共 {} 项。文件夹包含其全部内容。",
                            self.paths.len()
                        ));
                        if d.connection == 3 {
                            msg.push_str("\n当前经中继传输，会消耗中继流量。")
                        }
                        if confirm(self.h, &msg) {
                            self.sending = true;
                            self.note = "正在提交发送请求…".into();
                            self.issue(Cmd::Send(
                                d.id.clone(),
                                self.paths.clone(),
                                d.connection == 3,
                            ))
                        }
                    }
                }
            }
            Change(field) => {
                if self.online {
                    let current = field.value(&self.cfg);
                    if matches!(field, backend::Field::Lan) && current && self.cfg.service_mode == 1
                    {
                        self.note = "仅局域网模式需开启局域网发现".into();
                    } else if current
                        || matches!(
                            field,
                            backend::Field::Quick
                                | backend::Field::CopyOnly
                                | backend::Field::Lan
                                | backend::Field::Stun
                        )
                        || confirm(
                            self.h,
                            "确认重新开启该功能？剪贴板内容可能自动同步给已配对的设备。",
                        )
                    {
                        self.issue(Cmd::Change(field, current))
                    }
                }
            }
            Generate => self.issue(Cmd::Pair),
            Join => {
                let s = text(self.edit);
                let mut p = s.split_whitespace();
                if let Some(code) = p.next() {
                    self.issue(Cmd::Join(
                        code.to_owned(),
                        p.next().unwrap_or_default().into(),
                    ))
                } else {
                    self.note = "请输入另一台电脑的配对码".into()
                }
            }
            Retry(i) => {
                if let Some(t) = self.tasks.get(i) {
                    if confirm(self.h, &format!("继续向 {} 传输这批文件？", t.device_name))
                    {
                        self.issue(Cmd::Retry(t.id.clone()))
                    }
                }
            }
            Cancel(i) => {
                if let Some(t) = self.tasks.get(i) {
                    if confirm(self.h, "确定取消这次传输？") {
                        self.issue(Cmd::Cancel(t.id.clone()))
                    }
                }
            }
        }
        self.redraw()
    }
    unsafe fn receive(&mut self, message: Reply) {
        let shown = IsWindowVisible(self.h).as_bool();
        match message {
            Reply::Online => {
                self.online = true;
                if !self.quick {
                    self.issue(Cmd::Home);
                }
                if shown {
                    self.read()
                }
            }
            Reply::Offline => {
                let lost = self.online;
                self.online = false;
                self.searching = false;
                self.pending = false;
                self.sending = false;
                self.paste_into = None;
                self.rows.clear();
                self.peers.clear();
                self.tasks.clear();
                self.code.clear();
                self.pending_pair = None;
                if lost && self.managed {
                    PostQuitMessage(0);
                }
            }
            Reply::Home(status, devices, cfg) => {
                self.status = status;
                if !self.quick {
                    crate::share::update(&devices.peers);
                }
                self.fingerprint = devices.self_.unwrap_or_default().public_key_fingerprint;
                self.peers = devices
                    .peers
                    .into_iter()
                    .filter(|p| p.pairing_session.is_empty())
                    .collect();
                let refresh = self.page == SERVICE
                    && !self.editing
                    && shown
                    && (self.mode != cfg.service_mode
                        || self.cfg.custom_signaling_url != cfg.custom_signaling_url);
                self.cfg = cfg;
                if refresh {
                    self.mode = self.cfg.service_mode.max(1);
                    self.edit_layout(true);
                }
                self.update_binding();
            }
            Reply::Dirty(bits) => {
                if bits & 2 != 0 && !self.quick {
                    self.issue(Cmd::Home)
                }
                if shown
                    && ((bits & 1 != 0 && self.page <= FAV)
                        || (bits & 4 != 0 && self.page == TASKS))
                {
                    self.read()
                }
            }
            Reply::Rows(q, f, rows) => {
                if shown && self.page <= FAV && q == self.query && f == self.filter {
                    self.searching = false;
                    let keep = self.rows.get(self.selected).map(|r| &r.id);
                    self.selected = rows
                        .iter()
                        .position(|r| Some(&r.id) == keep)
                        .unwrap_or_default();
                    self.rows = rows;
                    if self.selected < self.offset || self.selected >= self.offset + self.capacity()
                    {
                        self.offset = self.selected.saturating_sub(self.capacity() - 1);
                    }
                }
            }
            Reply::Preview(id, path) => {
                if shown && self.preview && self.preview_id == id {
                    self.image_path = Some(path);
                }
            }
            Reply::Transfers(list) => {
                if shown && self.page == TASKS {
                    self.tasks = list
                }
            }
            Reply::Applied(token) => {
                if !self.pending || token != self.apply_token {
                    return;
                }
                self.pending = false;
                let dest = self.paste_into.take();
                if self.quick && shown && GetForegroundWindow() == self.h {
                    self.dismiss(true);
                    if let Some(h) = dest {
                        if !paste(h) {
                            tell(self.h, "内容已复制。原窗口没有恢复焦点，请手动粘贴。")
                        }
                    }
                } else {
                    self.note = "已复制到剪贴板".into()
                }
            }
            Reply::SendResult(peer, status) => {
                let text = format!(
                    "发往 {} 的文件{}",
                    crate::share_types::label(&peer),
                    task_name(&status)
                );
                crate::share::notify(self.h, "FerryNative", &text);
            }
            Reply::Sent => {
                self.sending = false;
                self.paths.clear();
                self.target.clear();
                if shown && !self.quick {
                    self.go(TASKS)
                }
            }
            Reply::Notice(n) => {
                self.note = n.into();
                if self.quick && shown {
                    let _ = SetTimer(self.h, 10, 1700, None);
                }
                if !self.quick {
                    self.issue(Cmd::Home);
                }
                if shown {
                    self.read()
                }
            }
            Reply::Error(n) => {
                self.searching = false;
                self.sending = false;
                self.pending = false;
                self.paste_into = None;
                self.note = n.into();
            }
            Reply::Code(r) => {
                self.code = r.code;
                self.expires = r.expires_at_unix;
                let _ = SetTimer(self.h, 9, 1000, None);
            }
            Reply::Pair(p) => {
                if self.managed || self.page == DEVICES || !self.code.is_empty() {
                    self.pending_pair = Some(p)
                }
            }
        }
        if let Some(d) = self.pending_pair.take() {
            if !d.pairing_session.is_empty()
                && d.pairing_session != self.last_session
                && !self.fingerprint.is_empty()
                && !d.public_key_fingerprint.is_empty()
            {
                self.last_session = d.pairing_session.clone();
                let yes=confirm(self.h,&format!("确认与 {} 配对？\n仅在两端显示的两条指纹均一致时同意。\n\n本机    {}\n对方    {}\n\n配对后，启用的内容会自动同步。",d.name,self.fingerprint,d.public_key_fingerprint));
                self.issue(Cmd::Confirm(d.pairing_session, yes));
                self.code.clear()
            }
        }
        self.redraw()
    }
    unsafe fn dispatch(&mut self, m: MSG) {
        if self.recording && matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            let key = VIRTUAL_KEY(m.wParam.0 as u16);
            match key {
                VK_ESCAPE => {
                    self.recording = false;
                    self.note.clear();
                }
                VK_MENU | VK_CONTROL | VK_SHIFT | VK_LWIN | VK_RWIN => return,
                _ => {
                    if let Some(key) = Binding::capture(key.0) {
                        self.save_key(key)
                    } else {
                        self.note = "请使用修饰键加字母、数字等，或单独使用功能键".into();
                    }
                }
            }
            self.redraw();
            return;
        }
        if self.quick
            && (m.hwnd == self.h || m.hwnd == self.edit)
            && (m.message == WM_SYSKEYDOWN || m.message == WM_KEYDOWN)
        {
            let key = VIRTUAL_KEY(m.wParam.0 as u16);
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            let alt = GetKeyState(VK_MENU.0 as i32) < 0;
            let ctrl_index = self.cfg.quick_paste_index_modifier == "ctrl";
            if alt && key == VK_P {
                if m.lParam.0 & (1 << 30) == 0 {
                    self.action(Action::Preview);
                }
                return;
            }
            if ctrl && key == VK_D {
                if m.lParam.0 & (1 << 30) == 0 {
                    self.action(Action::Star(self.selected));
                }
                return;
            }
            if (VK_1.0..=VK_9.0).contains(&key.0)
                && (if ctrl_index {
                    ctrl && !alt
                } else {
                    alt && !ctrl
                })
            {
                let index = (key.0 - VK_1.0) as usize;
                if index < self.rows.len() {
                    self.apply(index, false);
                }
                return;
            }
        }
        if m.message == WM_KEYDOWN && (m.hwnd == self.h || m.hwnd == self.edit) {
            let key = VIRTUAL_KEY(m.wParam.0 as u16);
            match key {
                VK_ESCAPE => {
                    self.action(Action::Close);
                    return;
                }

                VK_F5 => {
                    self.action(Action::Refresh);
                    return;
                }
                VK_TAB if self.page <= FAV => {
                    if self.quick {
                        self.action(Action::FilterBy(
                            self.filter.step(GetKeyState(VK_SHIFT.0 as i32) < 0),
                        ));
                    } else {
                        self.action(Action::Flip);
                    }
                    return;
                }
                VK_UP | VK_DOWN if self.page <= FAV => {
                    self.move_by(if key == VK_UP { -1 } else { 1 });
                    return;
                }
                VK_PRIOR | VK_NEXT => {
                    self.action(Action::Next(if key == VK_PRIOR { -1 } else { 1 }));
                    return;
                }
                VK_RETURN if self.page <= FAV => {
                    self.action(Action::Use(self.selected));
                    return;
                }
                VK_RETURN if self.page == SERVICE && self.mode == 3 => {
                    self.action(Action::SaveServer);
                    return;
                }
                VK_RETURN if self.page == DEVICES => {
                    self.action(Action::Join);
                    return;
                }
                VK_F if GetKeyState(VK_CONTROL.0 as i32) < 0 && self.page <= FAV => {
                    let _ = SetFocus(self.edit);
                    return;
                }
                _ => {}
            }
        }
        if m.hwnd == self.h {
            match m.message {
                SHOW => {
                    self.main_window(HISTORY);
                    return;
                }
                DPI => {
                    let old = self.font;
                    let dpi = GetDpiForWindow(self.h);
                    self.font = font(self.edit, dpi, self.quick);
                    let _ = DeleteObject(old);
                    if IsWindowVisible(self.h).as_bool() {
                        self.edit_layout(false);
                    }
                    self.redraw();
                    return;
                }
                DROP => {
                    self.stage(dropped(m.wParam));
                    self.redraw();
                    return;
                }
                HOVER => {
                    if self.last_mouse != Some(m.lParam.0) {
                        self.last_mouse = Some(m.lParam.0);
                        let d = GetDpiForWindow(self.h) as i32;
                        let x = m.lParam.0 as i16 as i32 * 96 / d;
                        let y = (m.lParam.0 >> 16) as i16 as i32 * 96 / d;
                        let hover = self.hits.iter().find_map(|(a, action)| match action {
                            Action::Use(i) if a.inside(x, y) => Some(*i),
                            _ => None,
                        });
                        if self.hover != hover {
                            self.hover = hover;
                            self.redraw();
                        }
                    }
                    return;
                }
                CLICK => {
                    let d = GetDpiForWindow(self.h) as i32;
                    let x = m.lParam.0 as i16 as i32 * 96 / d;
                    let y = (m.lParam.0 >> 16) as i16 as i32 * 96 / d;
                    if let Some((_, a)) = self.hits.iter().find(|(r, _)| r.inside(x, y)) {
                        self.action(a.clone())
                    }
                    return;
                }
                SCROLL => {
                    self.page_by(if (m.wParam.0 >> 16) as i16 > 0 { -2 } else { 2 });
                    return;
                }
                CHANGE => {
                    if self.page == SERVICE
                        && self.mode == 3
                        && IsWindowVisible(self.h).as_bool()
                        && text(self.edit) != self.cfg.custom_signaling_url
                    {
                        self.editing = true;
                        self.note.clear();
                        self.redraw();
                    }
                    if self.page <= FAV && IsWindowVisible(self.h).as_bool() {
                        let v = text(self.edit);
                        if self.query != v {
                            self.query = v;
                            self.searching = self.online;
                            self.note.clear();
                            self.hover = None;
                            self.offset = 0;
                            self.selected = 0;
                            self.rows.clear();
                            self.redraw();
                            let _ = SetTimer(self.h, 8, 110, None);
                        }
                    }
                    return;
                }
                WM_TIMER if m.wParam.0 == 8 => {
                    let _ = KillTimer(self.h, 8);
                    if self.page <= FAV && IsWindowVisible(self.h).as_bool() {
                        self.read()
                    }
                    return;
                }
                WM_TIMER if m.wParam.0 == crate::share::NOTICE_TIMER => {
                    crate::share::clear_notice(self.h);
                    return;
                }
                WM_TIMER if m.wParam.0 == 10 => {
                    let _ = KillTimer(self.h, 10);
                    self.note.clear();
                    self.redraw();
                    return;
                }
                WM_TIMER if m.wParam.0 == 9 => {
                    if self.code.is_empty()
                        || std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs() as i64
                            >= self.expires
                    {
                        let _ = KillTimer(self.h, 9);
                        self.code.clear();
                        self.redraw()
                    }
                    return;
                }
                LEAVE => {
                    if self.recording {
                        self.recording = false;
                        self.note.clear();
                        self.redraw();
                    }
                    if self.quick
                        && GetForegroundWindow() != self.h
                        && IsWindowEnabled(self.h).as_bool()
                    {
                        self.dismiss(false)
                    }
                    return;
                }
                CLOSE => {
                    self.action(Action::Close);
                    return;
                }
                RENDER_ERROR => {
                    if self.render_errors > 1 {
                        tell(self.h, "Direct2D 初始化失败，请检查 Windows 图形环境。");
                        PostQuitMessage(1);
                        return;
                    }
                    self.render_errors += 1;
                    self.redraw();
                    return;
                }
                _ => {}
            }
        }
        let _ = TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    unsafe fn destroy(&self) {
        let _ = UnregisterHotKey(self.h, 1);
        draw::release(self.h);
        let _ = DestroyWindow(self.h);
        let _ = DeleteObject(self.font);
    }
    pub unsafe fn start(
        &mut self,
        hidden: bool,
        paths: Vec<String>,
        picker: &mut Self,
        rx: std::sync::mpsc::Receiver<(bool, Reply)>,
    ) {
        if !hidden {
            self.main_window(if paths.is_empty() { HISTORY } else { SEND });
            self.paths = paths;
            self.redraw()
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.hwnd == self.h && m.message == DATA {
                while let Ok((quick, reply)) = rx.try_recv() {
                    if quick {
                        picker.receive(reply);
                        continue;
                    }
                    match &reply {
                        Reply::Online => picker.receive(Reply::Online),
                        Reply::Offline => picker.receive(Reply::Offline),
                        Reply::Dirty(bits) if bits & 1 != 0 => picker.receive(Reply::Dirty(1)),
                        Reply::Home(_, _, cfg) => {
                            picker.cfg = cfg.clone();
                            picker.redraw();
                        }
                        _ => {}
                    }
                    self.receive(reply);
                }
            } else if self.recording && m.message == WM_HOTKEY {
                self.recording = false;
                self.note = "快捷键未改变".into();
                self.redraw();
            } else if (m.hwnd == self.h && m.message == WM_HOTKEY && m.wParam.0 == 1)
                || (!self.recording
                    && !self.cfg.quick_paste_disabled
                    && m.message == WM_KEYDOWN
                    && m.wParam.0 == VK_F2.0 as usize
                    && m.lParam.0 & (1 << 30) == 0)
            {
                picker.pop();
                if picker.previous == self.h {
                    picker.previous = HWND::default();
                }
            } else if m.hwnd == picker.h || m.hwnd == picker.edit {
                picker.dispatch(m)
            } else {
                self.dispatch(m)
            }
        }
        crate::share::clear_notice(self.h);
        crate::share::update(&[]);
        picker.destroy();
        self.destroy();
    }
}

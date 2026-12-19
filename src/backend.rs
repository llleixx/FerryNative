use crate::pb::{self, daemon_service_client::DaemonServiceClient as Client};
use serde::Deserialize;
use std::{path::PathBuf, sync::mpsc, time::Duration};
use tokio::{sync::mpsc as queue, time};
use tonic::{
    transport::{Channel, Endpoint},
    Request, Status,
};

#[derive(Deserialize)]
struct Handshake {
    port: u16,
    token: String,
}
fn directory() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = std::env::var_os("FERRY_TEST_DATA") {
        return PathBuf::from(path);
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("PasteFerry")
}

pub struct Connection {
    client: Client<Channel>,
    key: tonic::metadata::AsciiMetadataValue,
}
impl Connection {
    fn req<T>(&self, t: T) -> Request<T> {
        let mut r = Request::new(t);
        r.metadata_mut()
            .insert("x-pasteferry-token", self.key.clone());
        r
    }
    pub async fn connect() -> Result<Self, Box<dyn std::error::Error>> {
        let h: Handshake =
            serde_json::from_slice(&std::fs::read(directory().join("daemon.json"))?)?;
        let ch = Endpoint::from_shared(format!("http://127.0.0.1:{}", h.port))?
            .connect_timeout(Duration::from_secs(2))
            .connect()
            .await?;
        let mut key: tonic::metadata::AsciiMetadataValue = h.token.parse()?;
        key.set_sensitive(true);
        Ok(Self {
            client: Client::new(ch),
            key,
        })
    }
    pub async fn request(&mut self, cmd: Cmd) -> Result<Reply, Status> {
        use Cmd::*;
        macro_rules! get {
            ($f:ident,$r:expr) => {{
                let q = self.req($r);
                self.client.$f(q).await?.into_inner()
            }};
        }
        let ok = match cmd {
            Read(query, filter) => {
                let req = filter.request(query.clone());
                return Ok(Reply::Rows(query, filter, get!(list_history, req).records));
            }
            Preview(id) => {
                let result = self
                    .client
                    .get_image_preview(self.req(pb::GetImagePreviewRequest {
                        clip_id: id.clone(),
                        index: 0,
                    }))
                    .await;
                return Ok(Reply::Preview(
                    id,
                    result.ok().map(|r| r.into_inner().path).unwrap_or_default(),
                ));
            }
            Home => {
                return Ok(Reply::Home(
                    get!(get_status, pb::Empty {}),
                    get!(list_devices, pb::Empty {}),
                    Box::new(get!(get_config, pb::Empty {})),
                ))
            }
            Transfers => {
                return Ok(Reply::Transfers(
                    get!(
                        list_transfers,
                        pb::ListTransfersRequest {
                            limit: 80,
                            ..Default::default()
                        }
                    )
                    .transfers,
                ))
            }
            Apply(id, plain, token) => {
                get!(
                    apply_to_clipboard,
                    pb::ApplyToClipboardRequest {
                        clip_id: id,
                        plain_text: plain
                    }
                );
                return Ok(Reply::Applied(token));
            }
            Favorite(id, on) => {
                get!(
                    set_favorite,
                    pb::SetFavoriteRequest {
                        clip_id: id,
                        favorite: on
                    }
                );
                "收藏已更新"
            }
            Fetch(id) => {
                get!(
                    fetch,
                    pb::FetchRequest {
                        clip_id: id,
                        preserve_clipboard: true
                    }
                );
                "已请求获取文件，完成后再次选择"
            }
            Send(device_id, paths, allow_relay) => {
                get!(
                    send_files,
                    pb::SendFilesRequest {
                        device_id,
                        paths,
                        allow_relay,
                        note: String::new()
                    }
                );
                return Ok(Reply::Sent);
            }
            Retry(id) => {
                get!(resume_transfer, pb::TransferRef { id });
                "已请求继续传输"
            }
            Cancel(id) => {
                get!(cancel_transfer, pb::TransferRef { id });
                "已请求取消"
            }
            Pair => return Ok(Reply::Code(get!(create_pairing_code, pb::Empty {}))),
            Join(code, address) => {
                let v = get!(
                    redeem_pairing_code,
                    pb::RedeemPairingCodeRequest { code, address }
                );
                let mut peer = v.peer.ok_or_else(|| Status::failed_precondition("peer"))?;
                peer.pairing_session = v.pairing_session;
                return Ok(Reply::Pair(peer));
            }
            Confirm(pairing_session, accept) => {
                get!(
                    confirm_pairing,
                    pb::ConfirmPairingRequest {
                        pairing_session,
                        accept
                    }
                );
                if accept {
                    "配对已确认"
                } else {
                    "已拒绝配对"
                }
            }
            Save(setting) => {
                let status = get!(get_status, pb::Empty {});
                if status.version.trim_start_matches('v') != "2.17.0" {
                    return Err(Status::failed_precondition("version"));
                }
                let mut cfg = get!(get_config, pb::Empty {});
                if !setting.apply(&mut cfg) {
                    return Err(Status::invalid_argument("setting"));
                }
                get!(update_config, cfg);
                "已保存设置"
            }
            Change(field, expected) => {
                let status = get!(get_status, pb::Empty {});
                if status.version.trim_start_matches('v') != "2.17.0" {
                    return Err(Status::failed_precondition("version"));
                }
                let mut cfg = get!(get_config, pb::Empty {});
                if field.value(&cfg) != expected {
                    return Err(Status::aborted("stale"));
                }
                field.set(&mut cfg, !expected);
                get!(update_config, cfg);
                "已保存设置"
            }
        };
        Ok(Reply::Notice(ok))
    }
}
#[derive(Clone, Debug)]
pub enum Field {
    Text,
    Rich,
    Image,
    Files,
    Auto,
    Receive,
    Quick,
    CopyOnly,
    Lan,
    Stun,
    Peer(String),
}
impl Field {
    pub fn value(&self, c: &pb::Config) -> bool {
        match self {
            Self::Text => c.sync_text,
            Self::Rich => c.sync_html,
            Self::Image => c.sync_image,
            Self::Files => c.sync_file,
            Self::Auto => !c.realtime_sync_disabled,
            Self::Receive => !c.receive_disabled,
            Self::Quick => !c.quick_paste_disabled,
            Self::CopyOnly => c.quick_paste_copy_only,
            Self::Lan => !c.lan_disabled,
            Self::Stun => c.only_own_stun,
            Self::Peer(id) => !c.sync_disabled_peers.contains(id),
        }
    }
    fn set(&self, c: &mut pb::Config, b: bool) {
        match self {
            Self::Text => c.sync_text = b,
            Self::Rich => c.sync_html = b,
            Self::Image => c.sync_image = b,
            Self::Files => c.sync_file = b,
            Self::Auto => c.realtime_sync_disabled = !b,
            Self::Receive => c.receive_disabled = !b,
            Self::Quick => c.quick_paste_disabled = !b,
            Self::CopyOnly => c.quick_paste_copy_only = b,
            Self::Lan => c.lan_disabled = !b,
            Self::Stun => c.only_own_stun = b,
            Self::Peer(id) => {
                c.sync_disabled_peers.retain(|x| x != id);
                if !b {
                    c.sync_disabled_peers.push(id.clone())
                }
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Filter {
    #[default]
    All,
    Text,
    Link,
    Image,
    File,
    Favorites,
}
impl Filter {
    pub const TABS: [Self; 6] = [
        Self::All,
        Self::Text,
        Self::Link,
        Self::Image,
        Self::File,
        Self::Favorites,
    ];
    pub fn step(self, back: bool) -> Self {
        Self::TABS[(self as usize + if back { 5 } else { 1 }) % 6]
    }
    fn request(self, query: String) -> pb::ListHistoryRequest {
        pb::ListHistoryRequest {
            limit: 150,
            query,
            favorites: self == Self::Favorites,
            links_only: self == Self::Link,
            kind_filter: match self {
                Self::Text => 1,
                Self::Image => 3,
                Self::File => 4,
                _ => 0,
            },
            ..Default::default()
        }
    }
}
pub enum Cmd {
    Home,
    Read(String, Filter),
    Preview(String),
    Transfers,
    Apply(String, bool, u64),
    Favorite(String, bool),
    Fetch(String),
    Send(String, Vec<String>, bool),
    Retry(String),
    Cancel(String),
    Pair,
    Join(String, String),
    Confirm(String, bool),
    Change(Field, bool),
    Save(crate::prefs::Preference),
}
pub enum Reply {
    Online,
    Offline,
    Dirty(u8),
    Home(pb::Status, pb::ListDevicesResponse, Box<pb::Config>),
    Rows(String, Filter, Vec<pb::ClipRecord>),
    Preview(String, String),
    Transfers(Vec<pb::Transfer>),
    Applied(u64),
    Sent,
    SendResult(String, String),
    Notice(&'static str),
    Error(&'static str),
    Code(pb::CreatePairingCodeResponse),
    Pair(pb::Device),
}
pub(crate) fn explain(err: Status) -> &'static str {
    use tonic::Code::*;
    match err.code() {
        NotFound => "未找到对应记录或设备，请刷新",
        InvalidArgument => "输入无效，请检查文件路径或配对码",
        FailedPrecondition => "条件不满足，请检查版本、设备或权限",
        Aborted => "状态有变化，请刷新后重试",
        PermissionDenied | Unauthenticated => "操作未获授权，请检查后台服务",
        ResourceExhausted => "资源或额度不足",
        Unavailable => "目标不可用，请确认双方在线",
        _ => "请求未完成，请检查服务与设备状态",
    }
}
pub fn run(
    notify: impl Fn() + Send + 'static,
) -> (
    queue::UnboundedSender<(bool, Cmd)>,
    mpsc::Receiver<(bool, Reply)>,
) {
    let (tx, mut cmds) = queue::unbounded_channel();
    let (out, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let send = |x| {
            if out.send(x).is_ok() {
                notify();
            }
        };
        let emit = |msg| send((false, msg));
        rt.block_on(async move {
            'retry: loop {
                if cmds.is_closed() { return; }
                let open = async {
                    let mut conn = Connection::connect().await?;
                    let request = conn.req(pb::SubscribeRequest::default());
                    let events = conn.client.subscribe(request).await?.into_inner();
                    Ok::<_,Box<dyn std::error::Error>>((conn, events))
                };
                if let Ok(Ok((mut conn, mut stream))) = time::timeout(Duration::from_secs(4), open).await {
                    emit(Reply::Online);
                    let mut dirty = 0u8;
                    let mut timer = time::interval(Duration::from_millis(200));
                    loop {
                        tokio::select! {
                            event = stream.message() => {
                                let Ok(Some(e)) = event else { break };
                                use pb::event::Payload::*;
                                match e.payload {
                                    Some(DeviceChanged(peer)) if !peer.pairing_session.is_empty() => emit(Reply::Pair(peer)),
                                    Some(ClipAdded(_) | ClipUpdated(_) | ClipRemoved(_)) => dirty |= 1,
                                    Some(DeviceChanged(_) | ConfigChanged(_) | StatusChanged(_)) => dirty |= 2,
                                    Some(TransferChanged(t)) => {
                                        dirty |= 4;
                                        if t.direction == 1 && matches!(t.status.as_str(),"done"|"declined"|"failed"|"interrupted"|"paused"){
                                            emit(Reply::SendResult(t.device_name,t.status));
                                        }
                                    }
                                    Some(TransferRemoved(_)) => dirty |= 4,
                                    _ => {}
                                }
                            }
                            _ = timer.tick(), if dirty != 0 => {
                                emit(Reply::Dirty(dirty));
                                dirty = 0;
                            }
                            cmd = cmds.recv() => {
                                let Some((quick, cmd)) = cmd else { return };
                                let reply = match time::timeout(Duration::from_secs(12), conn.request(cmd)).await {
                                    Ok(Ok(reply)) => reply,
                                    Ok(Err(e)) => Reply::Error(explain(e)),
                                    Err(_) => Reply::Error("请求超时，请核对结果后再试"),
                                };
                                send((quick, reply));
                            }
                        }
                    }
                }
                // Expired commands must never replay on reconnection.
                emit(Reply::Offline);
                let delay = time::sleep(Duration::from_secs(3));
                tokio::pin!(delay);
                loop {
                    tokio::select! {
                        _ = &mut delay => continue 'retry,
                        cmd = cmds.recv() => {
                            if cmd.is_none() { return }
                            emit(Reply::Offline);
                        }
                    }
                }
            }
        });
    });
    (tx, rx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires an unpaired private fixture daemon with FERRY_TEST_DATA"]
    async fn isolated_backend() {
        let path = directory().canonicalize().unwrap();
        assert!(std::env::var_os("FERRY_TEST_DATA").is_some());
        assert_eq!(path.file_name().unwrap(), "test-service");
        let mut conn = Connection::connect().await.unwrap();
        let Reply::Home(status, peers, cfg) = conn.request(Cmd::Home).await.unwrap() else {
            panic!()
        };
        assert!(
            peers.peers.is_empty()
                && !status.lan_enabled
                && !status.server_configured
                && cfg.realtime_sync_disabled
                && !cfg.sync_file
        );
        // Desktop Go builds reserve SubmitText for mobile. Use synthetic fixture rows.
        let Reply::Rows(_, _, rows) = conn
            .request(Cmd::Read("Ferry Native".into(), Filter::All))
            .await
            .unwrap()
        else {
            panic!()
        };
        assert!(!rows.is_empty());
        let id = rows[0].id.clone();
        conn.request(Cmd::Favorite(id.clone(), true)).await.unwrap();
        let Reply::Rows(_, _, favs) = conn
            .request(Cmd::Read("".into(), Filter::Favorites))
            .await
            .unwrap()
        else {
            panic!()
        };
        assert!(!favs.is_empty());
        conn.request(Cmd::Transfers).await.unwrap();
        let key = cfg.quick_paste_hotkey.clone();
        conn.request(Cmd::Save(crate::prefs::Preference::Shortcut(
            "ctrl+alt+f8".into(),
        )))
        .await
        .unwrap();
        let Reply::Home(_, _, after) = conn.request(Cmd::Home).await.unwrap() else {
            panic!()
        };
        assert_eq!(after.quick_paste_hotkey, "ctrl+alt+f8");
        assert_eq!(after.custom_signaling_url, cfg.custom_signaling_url);
        assert_eq!(after.service_mode, cfg.service_mode);
        conn.request(Cmd::Save(crate::prefs::Preference::Shortcut(key)))
            .await
            .unwrap();
        conn.request(Cmd::Change(Field::Rich, cfg.sync_html))
            .await
            .unwrap();
        conn.request(Cmd::Change(Field::Rich, !cfg.sync_html))
            .await
            .unwrap();
    }
    #[test]
    fn tabs_preserve_query_and_wrap() {
        for (idx, tab) in Filter::TABS.into_iter().enumerate() {
            let req = tab.request("测试".into());
            assert_eq!(req.query, "测试");
            assert_eq!(req.favorites, idx == 5);
            assert_eq!(req.links_only, idx == 2);
            assert_eq!(req.kind_filter, [0, 1, 0, 3, 4, 0][idx]);
            assert_eq!(tab.step(false).step(true), tab);
        }
        assert_eq!(Filter::All.step(true), Filter::Favorites);
    }
    #[test]
    fn selective_sync() {
        let mut c = pb::Config {
            sync_text: true,
            sync_file: false,
            ..Default::default()
        };
        let p = Field::Peer("test-a".into());
        p.set(&mut c, false);
        assert!(!p.value(&c) && Field::Peer("test-b".into()).value(&c));
        p.set(&mut c, true);
        assert!(p.value(&c) && c.sync_text && !c.sync_file)
    }
}

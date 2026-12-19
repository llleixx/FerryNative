//! Explorer only enumerates a local snapshot and passes the complete selection
//! down a private pipe. It never opens a network connection or walks a folder.
#[path = "../../src/share_types.rs"]
mod types;

use std::{
    cell::Cell,
    ffi::{c_void, OsString},
    io::{Read, Write},
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use types::*;
use windows::{
    core::{implement, w, IUnknown, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::*},
        UI::{Shell::*, WindowsAndMessaging::FindWindowW},
    },
};

const CLASS: GUID = GUID::from_u128(0x23523cd2_5a1c_4562_8a5b_59d939b9a8b1);
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
struct Lease;
impl Lease {
    fn new() -> Self {
        ACTIVE.fetch_add(1, Ordering::SeqCst);
        Self
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

fn install_dir() -> Result<PathBuf> {
    unsafe {
        let mut m = HMODULE::default();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(DllGetClassObject as *const () as _),
            &mut m,
        )?;
        let mut buf = vec![0; 32768];
        let n = GetModuleFileNameW(m, &mut buf) as usize;
        if n == 0 || n >= buf.len() {
            return Err(E_FAIL.into());
        }
        let path = PathBuf::from(OsString::from_wide(&buf[..n]));
        path.parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| E_FAIL.into())
    }
}
fn snapshot() -> Option<Vec<Target>> {
    unsafe {
        FindWindowW(w!("FerryNative.Desktop"), None).ok()?;
    }
    let file = std::fs::File::open(install_dir().ok()?.join(SNAPSHOT)).ok()?;
    let mut buf = Vec::new();
    file.take(65537).read_to_end(&mut buf).ok()?;
    if buf.len() > 65536 {
        return None;
    }
    serde_json::from_slice(&buf).ok()
}
fn paths(items: &IShellItemArray) -> Result<Vec<String>> {
    let n = unsafe { items.GetCount()? } as usize;
    if !(1..=MAX_ITEMS).contains(&n) {
        return Err(E_INVALIDARG.into());
    }
    let mut paths = Vec::with_capacity(n);
    let mut bytes = 0;
    for i in 0..n {
        let path = unsafe {
            let s = items
                .GetItemAt(i as u32)?
                .GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = s.to_string();
            CoTaskMemFree(Some(s.0.cast()));
            path.map_err(|_| E_INVALIDARG)?
        };
        bytes += path.len();
        if bytes > MAX_BYTES || !Path::new(&path).is_absolute() {
            return Err(E_INVALIDARG.into());
        }
        paths.push(path);
    }
    Ok(paths)
}
fn dispatch(dir: &Path, selection: &Selection) -> Result<()> {
    let payload = serde_json::to_vec(selection).map_err(|_| E_INVALIDARG)?;
    if payload.len() > MAX_BYTES {
        return Err(E_INVALIDARG.into());
    }
    let mut child = Command::new(dir.join("FerryNative.exe"))
        .current_dir(dir)
        .arg("--explorer-send")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| E_FAIL)?;
    child
        .stdin
        .take()
        .ok_or(E_FAIL)?
        .write_all(&payload)
        .map_err(|_| E_FAIL)?;
    Ok(())
}

#[implement(IExplorerCommand)]
struct Menu {
    _lease: Lease,
    index: u32,
    target: Option<Target>,
}
impl Menu {
    fn command(index: u32, target: Option<Target>) -> IExplorerCommand {
        Self {
            _lease: Lease::new(),
            index,
            target,
        }
        .into()
    }
}
impl IExplorerCommand_Impl for Menu_Impl {
    fn GetTitle(&self, _: Option<&IShellItemArray>) -> Result<PWSTR> {
        let s = match &self.target {
            Some(t) => t.title(),
            None if self.index == 0 => "通过 FerryNative 发送".to_owned(),
            None => "选择设备…".to_owned(),
        };
        unsafe { SHStrDupW(&HSTRING::from(s)) }
    }
    fn GetIcon(&self, _: Option<&IShellItemArray>) -> Result<PWSTR> {
        if self.index != 0 {
            return Err(E_NOTIMPL.into());
        }
        let exe = install_dir()?.join("FerryNative.exe");
        unsafe { SHStrDupW(&HSTRING::from(format!("{},0", exe.display()))) }
    }
    fn GetToolTip(&self, _: Option<&IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetCanonicalName(&self) -> Result<GUID> {
        let mut guid = CLASS;
        guid.data1 += self.index;
        Ok(guid)
    }
    fn GetState(&self, items: Option<&IShellItemArray>, _: BOOL) -> Result<u32> {
        if let Some(items) = items {
            if !(1..=MAX_ITEMS).contains(&(unsafe { items.GetCount()? } as usize)) {
                return Ok(ECS_HIDDEN.0 as u32);
            }
        }
        Ok(ECS_ENABLED.0 as u32)
    }
    fn Invoke(&self, items: Option<&IShellItemArray>, _: Option<&IBindCtx>) -> Result<()> {
        let selection = Selection {
            paths: paths(items.ok_or(E_INVALIDARG)?)?,
            target: self.target.clone(),
        };
        dispatch(&install_dir()?, &selection)
    }
    fn GetFlags(&self) -> Result<u32> {
        Ok(if self.index == 0 {
            ECF_HASSUBCOMMANDS.0 as u32
        } else {
            0
        })
    }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        if self.index != 0 {
            return Err(E_NOTIMPL.into());
        }
        Ok(Commands::make(snapshot().unwrap_or_default(), 0))
    }
}

#[implement(IEnumExplorerCommand)]
struct Commands {
    _lease: Lease,
    peers: Vec<Target>,
    offset: Cell<usize>,
}
impl Commands {
    fn make(peers: Vec<Target>, at: usize) -> IEnumExplorerCommand {
        Self {
            _lease: Lease::new(),
            peers,
            offset: Cell::new(at),
        }
        .into()
    }
}
impl IEnumExplorerCommand_Impl for Commands_Impl {
    fn Next(&self, n: u32, out: *mut Option<IExplorerCommand>, read: *mut u32) -> HRESULT {
        if out.is_null() || (read.is_null() && n != 1) {
            return E_POINTER;
        }
        let start = self.offset.get();
        // Last entry refreshes the device list outside Explorer, including on cold start.
        let end = (start + n as usize).min(self.peers.len() + 1);
        for i in start..end {
            let item = Menu::command(i as u32 + 1, self.peers.get(i).cloned());
            unsafe { out.add(i - start).write(Some(item)) }
        }
        self.offset.set(end);
        let k = (end - start) as u32;
        if !read.is_null() {
            unsafe { read.write(k) }
        }
        if k == n {
            S_OK
        } else {
            S_FALSE
        }
    }
    fn Skip(&self, n: u32) -> Result<()> {
        let end = self.offset.get() + n as usize;
        self.offset.set(end.min(self.peers.len() + 1));
        if end > self.peers.len() + 1 {
            return Err(windows::core::Error::from_hresult(S_FALSE));
        }
        Ok(())
    }
    fn Reset(&self) -> Result<()> {
        self.offset.set(0);
        Ok(())
    }
    fn Clone(&self) -> Result<IEnumExplorerCommand> {
        Ok(Commands::make(self.peers.clone(), self.offset.get()))
    }
}

#[implement(IClassFactory)]
struct Factory(Lease);
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Option<&IUnknown>,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> Result<()> {
        if out.is_null() || iid.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { out.write(std::ptr::null_mut()) }
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        unsafe { Menu::command(0, None).query(iid, out).ok() }
    }
    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            ACTIVE.fetch_add(1, Ordering::SeqCst);
        } else {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}
#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    if ACTIVE.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
#[no_mangle]
unsafe extern "system" fn DllGetClassObject(
    id: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if id.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    out.write(std::ptr::null_mut());
    if *id != CLASS {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory(Lease::new()).into();
    factory.query(iid, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::Interface;
    unsafe fn title(cmd: &IExplorerCommand) -> String {
        let s = cmd.GetTitle(None).unwrap();
        let name = s.to_string().unwrap();
        CoTaskMemFree(Some(s.0.cast()));
        name
    }
    #[test]
    fn factory_and_cascade() {
        unsafe {
            let mut out = std::ptr::null_mut();
            assert_eq!(
                DllGetClassObject(&CLASS, &IClassFactory::IID, &mut out),
                S_OK
            );
            let factory = IClassFactory::from_raw(out);
            let cmd: IExplorerCommand = factory.CreateInstance(None).unwrap();
            assert_eq!(cmd.GetFlags().unwrap(), ECF_HASSUBCOMMANDS.0 as u32);
            assert_eq!(title(&cmd), "通过 FerryNative 发送");
            let peers = vec![Target {
                id: "1".into(),
                name: "A&B".into(),
                relay: true,
            }];
            let list = Commands::make(peers, 0);
            let mut items = [None, None, None];
            let mut n = 0;
            assert_eq!(list.Next(&mut items, Some(&mut n)), S_FALSE);
            assert_eq!(n, 2);
            assert_eq!(title(items[0].as_ref().unwrap()), "A&&B（中转）");
            assert_eq!(title(items[1].as_ref().unwrap()), "选择设备…");
            list.Reset().unwrap();
            let mut one = [None];
            assert_eq!(list.Next(&mut one, None), S_OK);
            assert_eq!(title(one[0].as_ref().unwrap()), "A&&B（中转）");
            assert!(cmd.Invoke(None, None).is_err());
            assert_eq!(DllCanUnloadNow(), S_FALSE);
        }
        assert_eq!(DllCanUnloadNow(), S_OK);
    }
    #[test]
    fn shell_preserves_mixed_selection() {
        let root = std::env::temp_dir().join(format!("Ferry-menu-{:?}", GUID::new().unwrap()));
        let file = root.join("中文 + & test.txt");
        let dir = root.join("目录");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, []).unwrap();
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let ids: [*const Common::ITEMIDLIST; 2] =
                [&file, &dir].map(|p| ILCreateFromPathW(&HSTRING::from(p.as_os_str())) as *const _);
            assert!(ids.iter().all(|x| !x.is_null()));
            let array = SHCreateShellItemArrayFromIDLists(&ids).unwrap();
            let result = paths(&array).unwrap();
            assert_eq!(result.len(), 2);
            assert_eq!(Path::new(&result[0]), file);
            assert_eq!(Path::new(&result[1]), dir);
            drop(array);
            for id in ids {
                ILFree(Some(id));
            }
            CoUninitialize();
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}

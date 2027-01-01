//! What is chosen in Explorer or on the desktop, to have a look at it without opening it.
use crate::util::{id, take};
use crate::wins::class;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Inside {
    /// The beginning of it.
    Text(String),
    /// To be drawn, or at least its icon.
    Picture,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub folder: bool,
    /// Seconds since 1970.
    pub when: i64,
    pub inside: Inside,
}

/// Whether Explorer or the desktop is in front.
pub fn here() -> bool {
    matches!(class(unsafe { GetForegroundWindow() }).as_str(), "CabinetWClass" | "Progman" | "WorkerW")
}
/// Whether the keys go to its files, and not to a name that is being written or to the search.
fn at_files(front: HWND) -> bool {
    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let known = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(front, None), &mut i) }.is_ok();
    known && matches!(class(i.hwndFocus).as_str(), "DirectUIHWND" | "SysListView32" | "SHELLDLL_DefView")
}
fn chosen(front: HWND) -> Result<String> {
    const BROWSER: GUID = GUID::from_u128(0x4c96be40_915c_11cf_99d3_00aa004ae837);
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let first = |d: IDispatch| -> Result<String> {
            let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&BROWSER)?;
            let v: IFolderView2 = b.QueryActiveShellView()?.cast()?;
            take_path(&v.GetSelection(false)?.GetItemAt(0)?)
        };
        if class(front) != "CabinetWClass" {
            let (at, mut h) = (VARIANT::from(CSIDL_DESKTOP as i32), 0);
            return first(all.FindWindowSW(&at, &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?);
        }
        // Each tab is one of them. The one that can be seen comes first in the window.
        let tab = FindWindowExW(Some(front), None, w!("ShellTabWindowClass"), None).ok();
        for i in 0..all.Count()? {
            let Ok(d) = all.Item(&VARIANT::from(i)) else { continue };
            let Ok(b) = d.cast::<IServiceProvider>().and_then(|s| s.QueryService::<IShellBrowser>(&BROWSER)) else { continue };
            let Ok(own) = b.GetWindow() else { continue };
            if Some(own) == tab || own == front {
                return first(d);
            }
        }
        Err(E_FAIL.into())
    }
}
unsafe fn take_path(i: &IShellItem) -> Result<String> {
    unsafe { i.GetDisplayName(SIGDN_FILESYSPATH).map(take) }
}

const LETTERS: usize = 60_000;
const LINES: usize = 250;
fn is_text(path: &Path) -> bool {
    const ENDS: &str =
        "txt md csv tsv log json jsonl xml yml yaml toml ini cfg conf env bat cmd ps1 sh py js ts jsx tsx css scss html htm rs c h cpp hpp cs java kt go rb php sql lua srt vtt gitignore patch diff";
    path.extension().is_some_and(|e| ENDS.split(' ').any(|k| e.eq_ignore_ascii_case(k)))
}
fn text(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(path).ok()?.take(LETTERS as u64).read_to_end(&mut b).ok()?;
    let s = match b[..] {
        [0xFF, 0xFE, ref rest @ ..] => String::from_utf16_lossy(&rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
        [0xEF, 0xBB, 0xBF, ref rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(&b).into_owned(),
    };
    (!s.contains('\0')).then(|| s.lines().take(LINES).map(|l| l.replace('\t', "    ").chars().take(400).collect::<String>()).collect::<Vec<_>>().join("\n"))
}

/// What is chosen there now. Asks Explorer, so not on the thread of the interface.
pub fn selected() -> Option<Look> {
    let front = unsafe { GetForegroundWindow() };
    if !here() || !at_files(front) {
        return None;
    }
    let front = id(front);
    // Explorer answers only to a thread like its own.
    let path = std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let path = chosen(crate::util::hwnd(front)).ok();
        CoUninitialize();
        path
    });
    let path = path.join().ok()??;
    let p = Path::new(&path);
    let m = p.metadata().ok()?;
    let inside = if m.is_file() && is_text(p) { text(p).map(Inside::Text) } else { None };
    Some(Look {
        name: p.file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned()),
        bytes: m.len(),
        folder: m.is_dir(),
        when: m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64,
        inside: inside.unwrap_or(Inside::Picture),
        path,
    })
}

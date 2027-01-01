//! Icons of the notification area that only Explorer knows. A program that was there before us is asked to send its icon
//! again, and not every one does: the display driver of NVIDIA does not. Windows writes down what every icon looked like and
//! whose it is, and Explorer says whether it has it now. Only how its program wants to hear of a click is nowhere to be read.
//! That is the same every time, so it is kept once we have heard it.
use crate::image::{self, Pixels};
use crate::util::{self, hwnd};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::*;

const LIST: &str = r"Control Panel\NotifyIconSettings";

/// One that Explorer has and we have not.
pub struct Missed {
    pub hwnd: isize,
    pub uid: u32,
    pub guid: u128,
    pub tip: String,
    pub image: Pixels,
}

/// What Windows has written down about an icon.
struct Noted {
    exe: String,
    uid: u32,
    guid: u128,
    tip: String,
    picture: Option<Vec<u8>>,
}
fn noted() -> Vec<Noted> {
    let read = |key: String| {
        let at = format!("{LIST}\\{key}");
        let exe = util::reg_text(HKEY_CURRENT_USER, &at, "ExecutablePath").filter(|e| !e.is_empty())?;
        let number = util::reg_bytes(HKEY_CURRENT_USER, &at, "UID").and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?)));
        Some(Noted {
            exe,
            uid: number.unwrap_or(0),
            guid: util::reg_bytes(HKEY_CURRENT_USER, &at, "IconGuid").map_or(0, |b| guid_of(&b)),
            tip: util::reg_text(HKEY_CURRENT_USER, &at, "InitialTooltip").unwrap_or_default(),
            picture: util::reg_bytes(HKEY_CURRENT_USER, &at, "IconSnapshot").filter(|b| !b.is_empty()),
        })
    };
    util::reg_keys(HKEY_CURRENT_USER, LIST).into_iter().filter_map(read).collect()
}
/// As it lies in memory, or written out.
fn guid_of(b: &[u8]) -> u128 {
    if let Ok(raw) = <[u8; 16]>::try_from(b) {
        return u128::from_le_bytes(raw);
    }
    let digits: String = util::utf16(b).chars().filter(char::is_ascii_hexdigit).collect();
    if digits.len() != 32 {
        return 0;
    }
    let Ok(n) = u128::from_str_radix(&digits, 16) else { return 0 };
    // The first three parts are numbers, which lie the other way round.
    let mut raw = n.to_be_bytes();
    raw[..4].reverse();
    raw[4..6].reverse();
    raw[6..8].reverse();
    u128::from_le_bytes(raw)
}
/// Is that the program? It is written down with the number of a known folder in front. Of a program that we may not ask, such
/// as one of the system, only the name of its file is known.
fn is_program(noted: &str, path: Option<&str>, file: &str) -> bool {
    let low = noted.to_lowercase();
    match path {
        Some(p) => p.to_lowercase().ends_with(low.rsplit_once('}').map_or(low.as_str(), |x| x.1)),
        None => !file.is_empty() && low.rsplit('\\').next() == Some(file.to_lowercase().as_str()),
    }
}
/// Does Explorer have it?
fn there(hwnd_: isize, uid: u32, guid: u128) -> bool {
    let (data1, data2, data3, data4) = {
        let b = guid.to_le_bytes();
        (u32::from_le_bytes([b[0], b[1], b[2], b[3]]), u16::from_le_bytes([b[4], b[5]]), u16::from_le_bytes([b[6], b[7]]), [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]])
    };
    let i = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: hwnd(hwnd_), uID: uid, guidItem: GUID { data1, data2, data3, data4 } };
    unsafe { Shell_NotifyIconGetRect(&i) }.is_ok()
}

/// Which of the windows has the icon: of the class that had it before, or of one that is called so.
fn likely(classes: &[String], known: Option<&str>) -> usize {
    let named = |c: &String| ["notifyicon", "tray"].iter().any(|n| c.to_lowercase().contains(n));
    classes.iter().position(|c| known == Some(c)).filter(|i| named(&classes[*i])).or_else(|| classes.iter().position(named)).or_else(|| classes.iter().position(|c| known == Some(c))).unwrap_or(0)
}

/// Look for icons that we have missed. `windows`: of the programs without an icon here. Asks Explorer, so it takes a while.
pub fn find(windows: Vec<isize>) -> Vec<Missed> {
    let names = util::process_names();
    // Process, its path, the name of its file, its windows.
    let mut programs: HashMap<u32, (Option<String>, String, Vec<isize>)> = HashMap::new();
    for w in windows {
        let pid = crate::wins::pid(hwnd(w));
        let new = || (util::process_path(pid), names.get(&pid).cloned().unwrap_or_default(), vec![]);
        programs.entry(pid).or_insert_with(new).2.push(w);
    }
    let (mut out, mut log) = (Vec::<Missed>::new(), String::new());
    for n in noted() {
        // A browser, and whatever is made of one, is many processes. One of them has the icon.
        let all: Vec<_> = programs.values().filter(|p| is_program(&n.exe, p.0.as_deref(), &p.1)).collect();
        let windows: Vec<isize> = all.iter().flat_map(|p| p.2.iter().copied()).collect();
        if windows.is_empty() {
            continue;
        }
        // One that is named by its GUID may be asked for without its window.
        let by_guid = || {
            let known = way(&format!("guid:{:032x}", n.guid)).map(|w| w.2);
            let classes: Vec<String> = windows.iter().map(|w| crate::wins::class(hwnd(*w))).collect();
            (n.guid != 0 && there(0, 0, n.guid)).then(|| windows[likely(&classes, known.as_deref())])
        };
        let owner = windows.iter().copied().find(|w| there(*w, n.uid, 0)).or_else(by_guid);
        log += &format!("{}\t{}\t{:032x}\t{}\t{} processes, {} windows\t{}\n", n.exe, n.uid, n.guid, n.tip, all.len(), windows.len(), if owner.is_some() { "there" } else { "not there" });
        let Some(w) = owner.filter(|w| !out.iter().any(|o| if n.guid != 0 { o.guid == n.guid } else { (o.hwnd, o.uid) == (*w, n.uid) })) else { continue };
        let drawn = n.picture.as_ref().and_then(|b| image::decode(b, 64).ok());
        let path = || all.iter().find_map(|p| p.0.as_ref());
        let Some(image) = drawn.or_else(|| crate::wins::icon(w)).or_else(|| crate::apps::icon(path()?, 32, false)) else {
            log += "\tno picture\n";
            continue;
        };
        out.push(Missed { hwnd: w, uid: n.uid, guid: n.guid, tip: n.tip.clone(), image });
    }
    let _ = std::fs::write(util::data_dir().join("tray-missed.txt"), log);
    out
}

/// How a program wants to hear of clicks on its icon: the message, the version, and the class of its window.
pub type Way = (u32, u32, String);
static MEMORY: Mutex<std::collections::BTreeMap<String, Way>> = Mutex::new(std::collections::BTreeMap::new());
fn file() -> PathBuf {
    util::data_dir().join("tray-ways.json")
}
pub fn load() {
    *MEMORY.lock().unwrap() = smooth_core::store::load(&file());
}
pub fn way(key: &str) -> Option<Way> {
    MEMORY.lock().unwrap().get(key).cloned()
}
/// Keep them for the next time.
pub fn learn(all: impl Iterator<Item = (String, Way)>) {
    let mut m = MEMORY.lock().unwrap();
    let mut news = false;
    for (key, way) in all {
        if m.get(&key) != Some(&way) {
            m.insert(key, way);
            news = true;
        }
    }
    if news {
        let _ = smooth_core::store::save(&file(), &*m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_window_with_the_icon_is_found() {
        let all = ["crashpad_SessionEndWatcher", "Chrome_WidgetWin_1", "Electron_NotifyIconHostWindow", "ATL:1"].map(String::from);
        assert_eq!(likely(&all, None), 2);
        assert_eq!(likely(&all, Some("crashpad_SessionEndWatcher")), 2, "that was a guess");
        assert_eq!(likely(&all[..2], Some("Chrome_WidgetWin_1")), 1);
        assert_eq!(likely(&all[..2], Some("gone")), 0);
    }
    #[test]
    fn a_program_is_known_by_what_windows_wrote_down() {
        let noted = r"{6D809377-6AF0-444B-8957-A3773F02200E}\NVIDIA Corporation\Display.exe";
        assert!(is_program(noted, Some(r"C:\Program Files\NVIDIA Corporation\display.exe"), ""));
        assert!(!is_program(noted, Some(r"C:\Other\display.exe"), "display.exe"));
        assert!(is_program(noted, None, "display.exe") && !is_program(noted, None, "") && !is_program(noted, None, "play.exe"));
        assert!(is_program(r"C:\Tools\a.exe", Some(r"c:\tools\A.exe"), ""));
    }
    #[test]
    fn a_guid_is_read_either_way() {
        let raw: [u8; 16] = [0x73, 0xae, 0x20, 0x78, 0xe3, 0x23, 0x29, 0x42, 0x82, 0xc1, 0xe4, 0x1c, 0xb6, 0x7d, 0x5b, 0x9c];
        let text: Vec<u8> = "{7820AE73-23E3-4229-82C1-E41CB67D5B9C}\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(guid_of(&text), guid_of(&raw));
        assert_eq!(guid_of(&raw) as u32, 0x7820_AE73);
        assert_eq!(guid_of(&[1, 2]), 0);
    }
}

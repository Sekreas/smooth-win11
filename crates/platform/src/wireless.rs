//! Asks mice and headphones with a receiver of their own how full their batteries are.
use smooth_core::bluetooth::Bluetooth;
use smooth_core::wireless::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// One of the parts a device shows itself with.
struct Part {
    file: Owned<HANDLE>,
    caps: HIDP_CAPS,
}
impl Part {
    fn open(path: &str) -> Option<Part> {
        unsafe {
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
            let to = |access: u32| CreateFileW(&HSTRING::from(path), access, share, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None);
            // Windows keeps the part with the pointer to itself. That one still answers without reading and writing.
            let file = Owned::new(to(GENERIC_READ.0 | GENERIC_WRITE.0).or_else(|_| to(0)).ok()?);
            let (mut data, mut caps) = (PHIDP_PREPARSED_DATA::default(), HIDP_CAPS::default());
            HidD_GetPreparsedData(*file, &mut data).then_some(())?;
            let read = HidP_GetCaps(data, &mut caps);
            let _ = HidD_FreePreparsedData(data);
            (read == HIDP_STATUS_SUCCESS).then_some(Part { file, caps })
        }
    }
    fn name(&self) -> String {
        let mut b = [0u16; 127];
        unsafe {
            let _ = HidD_GetProductString(*self.file, b.as_mut_ptr().cast(), size_of_val(&b) as u32);
        }
        String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or_default())
    }
    /// Read or write, but do not wait for ever: a mouse that sleeps says nothing.
    fn wait(&self, ms: u32, start: impl FnOnce(*mut OVERLAPPED) -> Result<()>) -> Option<usize> {
        unsafe {
            let event = Owned::new(CreateEventW(None, true, false, None).ok()?);
            let (mut o, mut n) = (OVERLAPPED { hEvent: *event, ..Default::default() }, 0);
            if let Err(e) = start(&mut o) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return None;
                }
                if WaitForSingleObject(*event, ms) != WAIT_OBJECT_0 {
                    let _ = CancelIoEx(*self.file, Some(&o));
                }
            }
            // Until this is back Windows may still write to what it was given.
            GetOverlappedResult(*self.file, &o, &mut n, true).ok()?;
            Some(n as usize)
        }
    }
    fn write(&self, b: &[u8]) -> Option<()> {
        self.wait(300, |o| unsafe { WriteFile(*self.file, Some(b), None, Some(o)) }).map(drop)
    }
    fn read(&self, ms: u32) -> Option<Vec<u8>> {
        let mut b = vec![0; self.caps.InputReportByteLength.into()];
        let n = self.wait(ms, |o| unsafe { ReadFile(*self.file, Some(&mut b), None, Some(o)) })?;
        b.truncate(n);
        Some(b)
    }

    /// Whether this is the part that knows about the battery.
    fn right(&self, way: Way) -> bool {
        let c = &self.caps;
        match way {
            Way::Lamzu => c.FeatureReportByteLength == 65,
            Way::Compx => c.UsagePage == 0xFF02 && c.InputReportByteLength == 17 && c.OutputReportByteLength == 17,
            Way::Audeze => c.UsagePage == 0xFF13 && c.Usage == 1 && c.InputReportByteLength > 0,
        }
    }
    fn level(&self, way: Way) -> Option<u8> {
        let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
        match way {
            Way::Lamzu => unsafe {
                let (ask, mut b) = (lamzu_ask(), [0u8; 65]);
                HidD_SetFeature(*self.file, ask.as_ptr().cast(), ask.len() as u32).then_some(())?;
                pause(100);
                HidD_GetFeature(*self.file, b.as_mut_ptr().cast(), b.len() as u32).then_some(())?;
                lamzu(&b)
            },
            Way::Compx => {
                self.write(&compx_ask())?;
                // It may have something else to say first.
                let end = Instant::now() + Duration::from_millis(500);
                std::iter::from_fn(|| self.read(end.saturating_duration_since(Instant::now()).as_millis() as u32)).take(20).find_map(|b| compx(&b))
            }
            Way::Audeze => {
                self.write(&audeze_ask())?;
                (0..10).find_map(|_| {
                    pause(60);
                    let mut b = vec![0u8; self.caps.InputReportByteLength.into()];
                    b[0] = 7;
                    unsafe { HidD_GetInputReport(*self.file, b.as_mut_ptr().cast(), b.len() as u32) }.then_some(())?;
                    audeze(&b)
                })
            }
        }
    }
}

fn paths() -> Vec<String> {
    unsafe {
        let (hid, mut n) = (HidD_GetHidGuid(), 0);
        if CM_Get_Device_Interface_List_SizeW(&mut n, &hid, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(&hid, None, &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        b.split(|c| *c == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// How long the last answer counts when a mouse has gone to sleep.
const ASLEEP: Duration = Duration::from_secs(1800);
static LAST: Mutex<Vec<(&str, u8, Instant)>> = Mutex::new(vec![]);

/// Those that are plugged in and known. One without an answer so far has no level and does not count as connected.
pub fn devices() -> Vec<Bluetooth> {
    // One look at a time.
    let mut last = LAST.lock().unwrap();
    let mut all: Vec<Bluetooth> = vec![];
    for path in paths() {
        let Some((maker, product)) = ids(&path) else { continue };
        let Some(m) = model(maker, product) else { continue };
        // On its cable a device is there twice.
        if all.iter().any(|d| d.name == m.name && d.battery.is_some()) {
            continue;
        }
        let Some(part) = Part::open(&path).filter(|p| p.right(m.way)) else { continue };
        // The receiver has its own name as long as there are no headphones on the other end.
        let alone = m.way == Way::Audeze && part.name().to_lowercase().ends_with("dongle");
        let level = if alone { None } else { part.level(m.way).filter(|v| *v > 0) };
        if let Some(v) = level {
            last.retain(|l| l.0 != m.name);
            last.push((m.name, v, Instant::now()));
        }
        let battery = level.or_else(|| last.iter().find(|l| !alone && l.0 == m.name && l.2.elapsed() < ASLEEP).map(|l| l.1));
        let found = Bluetooth { name: m.name.into(), connected: battery.is_some(), battery, kind: m.kind, container: u128::from(maker) << 16 | u128::from(product), audio: false };
        match all.iter_mut().find(|d| d.name == m.name) {
            Some(d) if level.is_some() || d.battery.is_none() => *d = found,
            Some(_) => {}
            None => all.push(found),
        }
    }
    all
}

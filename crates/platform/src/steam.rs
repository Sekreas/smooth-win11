//! Follows a download of Steam by the files it writes. Only reads.
//! Adapted from Smooth Light (https://github.com/RuslanAdyghe/smooth-liquid-glass) by RuslanAdyghe, by way of
//! https://github.com/123gg456atonix/smooth.
use crate::apps::steam_libs;
use crate::Post;
use smooth_core::steam::{Log, Meter, Progress, Weights, ENTRY};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime};

/// Nothing written for so long: Steam has gone without a word.
const SILENT: Duration = Duration::from_secs(180);

struct Watch {
    file: PathBuf,
    at: u64,
    log: Log,
    meter: Meter,
    begun: Instant,
    /// What is known of the download that is running.
    of: u32,
    lib: Option<PathBuf>,
    name: String,
    depots: HashMap<(u32, u64), Arrivals>,
}
/// The pieces of a depot.
struct Arrivals {
    weights: Option<Weights>,
    /// How far its list is read, and what that came to.
    at: u64,
    bytes: Option<u64>,
}
impl Arrivals {
    /// Read what has been added to the list.
    fn read(&mut self, list: &Path) -> Option<SystemTime> {
        let Ok(mut f) = File::open(list) else {
            (self.at, self.bytes) = (0, None);
            return None;
        };
        let m = f.metadata().ok()?;
        if m.len() < self.at {
            self.at = 0;
        }
        if self.at == 0 {
            (self.at, self.bytes) = (ENTRY, Some(0));
        }
        let fresh = m.len().saturating_sub(self.at) / ENTRY * ENTRY;
        let mut b = vec![];
        f.seek(SeekFrom::Start(self.at)).ok()?;
        f.take(fresh).read_to_end(&mut b).ok()?;
        let fresh = b.len() as u64 / ENTRY;
        self.at += fresh * ENTRY;
        let came = self.weights.as_ref().map_or(fresh * 900_000, |w| w.arrived(&b));
        self.bytes = self.bytes.map(|n| n + came);
        m.modified().ok()
    }
}
impl Watch {
    /// None without Steam.
    fn new() -> Option<Watch> {
        let root = steam_libs().into_iter().next()?;
        let file = root.join("logs").join("content_log.txt");
        Some(Watch { file, at: 0, log: Log::default(), meter: Meter::default(), begun: Instant::now(), of: 0, lib: None, name: String::new(), depots: HashMap::new() })
    }
    /// Read what has been added to the log.
    fn read(&mut self) -> Option<SystemTime> {
        let mut f = File::open(&self.file).ok()?;
        let m = f.metadata().ok()?;
        if m.len() < self.at {
            // It has begun another one.
            self.at = 0;
        }
        if m.len() > self.at {
            f.seek(SeekFrom::Start(self.at)).ok()?;
            let mut r = BufReader::with_capacity(64 << 10, f);
            let mut line = vec![];
            while let Ok(n) = r.read_until(b'\n', &mut line) {
                if line.last() != Some(&b'\n') {
                    // Nothing more, or the rest is yet to be written.
                    break;
                }
                self.at += n as u64;
                self.log.line(&String::from_utf8_lossy(&line));
                line.clear();
            }
        }
        m.modified().ok()
    }
    fn look(&mut self) -> Option<Progress> {
        let mut heard = self.read()?;
        if !self.log.running && !self.log.paused || !awake() {
            self.depots.clear();
            return None;
        }
        if self.of != self.log.start {
            self.depots.clear();
            let manifest = format!("steamapps/appmanifest_{}.acf", self.log.app);
            let found = steam_libs().into_iter().find_map(|l| Some((std::fs::read_to_string(l.join(&manifest)).ok()?, l)));
            let (text, lib) = found?;
            self.of = self.log.start;
            self.name = smooth_core::feeds::vdf(&text, "name").first().map_or(String::new(), |n| n.to_string());
            self.lib = Some(lib);
        }
        let lib = self.lib.as_ref()?;
        let root = self.file.parent()?.parent()?;
        for d in &self.log.depots {
            let a = self.depots.entry((d.id, d.manifest)).or_insert_with(|| Arrivals {
                weights: std::fs::read(root.join(format!("depotcache/{}_{}.manifest", d.id, d.manifest))).ok().and_then(|m| Weights::read(&m)),
                at: 0,
                bytes: None,
            });
            if let Some(t) = a.read(&lib.join(format!("steamapps/downloading/state_{}_{}.patch", self.log.app, d.id))) {
                heard = heard.max(t);
            }
        }
        if !self.log.paused && SystemTime::now().duration_since(heard).is_ok_and(|t| t > SILENT) {
            return None;
        }
        let depots = &self.depots;
        let arrived = |id: u32| depots.iter().find(|(k, _)| k.0 == id).and_then(|(_, a)| a.bytes);
        let whole = |d: &smooth_core::steam::Depot| depots.get(&(d.id, d.manifest)).and_then(|a| a.weights.as_ref()).map(|w| w.bytes);
        let p = self.meter.step(&self.log, self.begun.elapsed().as_secs_f64(), arrived, whole);
        Some(Progress { name: self.name.clone(), ..p })
    }
}

/// Whether Steam is there. It takes its number back when it closes.
fn awake() -> bool {
    crate::util::reg_u32(windows::Win32::System::Registry::HKEY_CURRENT_USER, r"Software\Valve\Steam\ActiveProcess", "pid").is_some_and(|p| p != 0)
}

/// Which one is the present one. Those before it end with their next look.
static TURN: AtomicU32 = AtomicU32::new(0);
pub fn stop() {
    TURN.fetch_add(1, Relaxed);
}
/// Tells when the download is a hundredth further, has paused or is over. Without Steam it ends at once.
pub fn start(post: Post<Option<Progress>>) {
    let me = TURN.fetch_add(1, Relaxed) + 1;
    crate::util::thread("steam", move || {
        let Some(mut w) = Watch::new() else { return };
        let seen = |p: &Option<Progress>| p.as_ref().map(|p| (p.app, (p.part() * 100.0) as u8, p.paused));
        let mut last = None;
        while TURN.load(Relaxed) == me {
            let now = w.look();
            let (busy, is) = (now.is_some(), seen(&now));
            if is != last {
                last = is;
                post(now);
            }
            std::thread::sleep(Duration::from_secs(if busy { 2 } else { 10 }));
        }
    });
}

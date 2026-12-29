//! A notification on a card of its own, in a corner of the screen.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::i18n::{pair, tr};
use smooth_core::{rect, Rect};

const W: f32 = 320.0;
/// The picture that comes with it: small, beside the words.
const THUMB: (f32, f32) = (84.0, 52.0);
/// Where the words begin, and how wide they may be.
const X: f32 = 60.0;
const WORDS: f32 = W - X - 16.0;
const TOP: f32 = 54.0;
/// Four lines.
const MOST: f32 = 68.0;

/// What it says, and where a click on it leads.
pub fn whole(t: &Toast) -> (String, Act) {
    let act = match &t.to {
        To::Sender | To::Flash | To::Timer(_) | To::Event(_) => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::File(p) if smooth_core::downloads::starts_something(p) => Act::Reveal(p.clone()),
        To::File(p) => Act::Url(p.clone()),
        To::Update => Act::Open(What::Update),
        To::Shot(p) => Act::Edit(p.clone()),
    };
    (pair(t.note.whole_sender(), format!("{}. {}", t.note.title, t.note.body)), act)
}
/// A right click on it leads to a menu about whoever sent it, if that is not us.
pub fn about(st: &State, n: &smooth_platform::notify::Note, flash: bool) -> Option<Act> {
    (!n.aumid.is_empty()).then(|| Act::Open(What::Menu(Menu::Sender(st.sender(n), flash))))
}
/// What else can be done about it: the words on the button, what they mean, and how wide it is.
pub fn extra(sh: &Shared, t: &Toast) -> Option<(String, &'static str, Act, f32)> {
    let (label, name, act) = match &t.to {
        To::Timer(_) => (format!("+5 {}", tr("min")), tr("Five more minutes"), Act::Snooze),
        To::Event(Some(link)) => (tr("Join").into(), tr("Join"), Act::Join(link.clone())),
        _ => return None,
    };
    let w = sh.measure(&label, 13.0, 600, None).0.ceil() + 24.0;
    Some((label, name, act, w))
}
/// Who it is from, or the file or the colour it is about.
pub fn face(ui: &mut Ui, t: &Toast, r: Rect) {
    let n = &t.note;
    if let To::File(p) = &t.to {
        return ui.picture(&IconRef::File(p.clone()), r.center(32.0, 32.0));
    }
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.sign(g::BELL, r, 20.0, ui.c.dim),
    }
}

/// How wide the words below the title are.
fn words(st: &State) -> f32 {
    WORDS - if picture(st).is_some() { THUMB.0 + 10.0 } else { 0.0 }
}
/// The picture that comes with it, unless it is a screenshot, which has a card of its own.
fn picture(st: &State) -> Option<&str> {
    st.toast.as_ref().filter(|t| !matches!(t.to, To::Shot(_)))?.note.picture.as_deref()
}
/// All of the picture, as large as it fits.
fn thumb(ui: &mut Ui, path: &str, r: Rect) {
    ui.plate(r, 8.0, ui.c.well);
    if let Some(b) = ui.st.icon(&format!("{}{path}", crate::icons::BIG)) {
        let k = (r.w / b.w.max(1) as f32).min(r.h / b.h.max(1) as f32);
        let q = r.center(b.w as f32 * k, b.h as f32 * k);
        ui.p.image(&b, q, if q.w > r.w - 2.0 && q.h > r.h - 2.0 { 8.0 } else { 3.0 }, 1.0);
    }
    ui.p.stroke(r, 8.0, 1.0, ui.c.line);
}
pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    if st.toast.as_ref().is_some_and(|t| matches!(t.to, To::Shot(_))) {
        return (W, THUMB.1 + 24.0);
    }
    let body = st.toast.as_ref().map_or("", |t| &t.note.body);
    let h = if body.is_empty() { 0.0 } else { sh.measure(body, 12.5, 400, Some(words(st))).1.min(MOST).ceil() + 1.0 };
    (W, TOP + h.max(if picture(st).is_some() { THUMB.1 } else { 0.0 }) + 14.0)
}
pub fn draw(ui: &mut Ui) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.toast else { return };
    let n = &t.note;
    let (label, act) = whole(t);
    let s = ui.spot(a, &label, 0.0, act);
    s.glow = Some(super::radius(st, &What::Note, (a.w, a.h)));
    s.take = if matches!(t.to, To::Shot(_)) { st.shot.map(|s| s.id) } else { super::bar::offered(st) };
    s.alt = about(st, n, t.to == To::Flash).unwrap_or(Act::None);
    if !matches!(t.to, To::Shot(_)) {
        face(ui, t, rect(12.0, 15.0, 36.0, 36.0));
    }
    if let To::Shot(p) = &t.to {
        thumb(ui, p, rect(12.0, 12.0, THUMB.0, THUMB.1));
        let x = THUMB.0 + 26.0;
        ui.text(&n.title, rect(x, a.cy() - 19.0, a.w - x - 42.0, 20.0), 13.5, 600, c.text);
        ui.text(tr("Draw on it"), rect(x, a.cy() + 1.0, a.w - x - 42.0, 17.0), 12.0, 400, c.dim);
        ui.icon_button(rect(a.w - 38.0, 8.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        return;
    }
    ui.text(&n.app, rect(X, 13.0, WORDS - 58.0, 17.0), 11.5, 400, c.faint);
    ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(X, 31.0, WORDS, 20.0), 13.5);
    if let Some(p) = picture(st) {
        thumb(ui, p, rect(a.w - 14.0 - THUMB.0, TOP, THUMB.0, THUMB.1));
    }
    ui.p.text(&n.body, rect(X, TOP, words(st), a.h - TOP - 14.0), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    if let Some((label, name, act, w)) = extra(ui.p.shared(), t) {
        ui.button(rect(a.w - w - 14.0, a.h - 42.0, w, 28.0), None, &label, Kind::Normal, act).label = name.into();
    }
    ui.icon_button(rect(a.w - 38.0, 8.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    if let To::File(p) = &t.to {
        ui.icon_button(rect(a.w - 68.0, 8.0, 28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
    }
}

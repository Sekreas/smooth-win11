//! A look at a file that is chosen in Explorer.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_platform::look::Inside;

const PAD: f32 = 16.0;
const HEAD: f32 = 40.0;
const LINE: f32 = 18.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    ((ctx.w * 0.62).min(980.0), (ctx.h * 0.74).min(720.0))
}
/// The key of its picture.
pub fn key(path: &str) -> String {
    format!("{}{path}", crate::icons::LOOK)
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(l) = &st.looked else { return };
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(10.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::FOLDER, tr("Show in folder"), Act::Reveal(l.path.clone()));
    ui.button(head.cut_right(90.0).center(82.0, 32.0), None, tr("Open"), Kind::Normal, Act::Url(l.path.clone()));
    head.cut_left(4.0);
    ui.picture(&IconRef::File(l.path.clone()), head.cut_left(30.0).center(26.0, 26.0));
    head.cut_left(10.0);
    let what = if l.folder { tr("Folder").to_string() } else { bytes(l.bytes) };
    ui.text(&l.name, rect(head.x, head.y + 1.0, head.w, 20.0), 14.0, 600, c.text);
    ui.text(&format!("{what} · {}", super::home::ago(st, l.when)), rect(head.x, head.y + 21.0, head.w, 17.0), 12.0, 400, c.dim);
    ui.plate(a, 14.0, c.well);
    match &l.inside {
        Inside::Text(t) => ui.out.body = Some((a.inset(14.0, 12.0), t.lines().count().max(1) as f32 * LINE)),
        Inside::Picture => {
            if let Some(b) = st.icon(&key(&l.path)) {
                let (w, h) = (b.w as f32, b.h as f32);
                // Small ones stay as they are.
                let k = (a.w / w).min(a.h / h).min(1.0);
                ui.p.image(&b, a.center(w * k, h * k), 8.0, 1.0);
            }
        }
    }
}
pub fn body(ui: &mut Ui) {
    let Some(Inside::Text(t)) = ui.st.looked.as_ref().map(|l| &l.inside) else { return };
    let mut a = ui.p.area();
    for line in t.lines() {
        ui.p.text(line, a.cut_top(LINE), TextStyle { size: 13.0, weight: 400, align: Align::Left, color: ui.c.text, wrap: false });
    }
}

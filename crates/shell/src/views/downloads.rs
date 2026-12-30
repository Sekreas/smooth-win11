//! What was downloaded lately, above its button behind the apps.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

/// The folder, and at the same time the key of its icon.
pub const FOLDER: &str = "shell:Downloads";
const PAD: f32 = 14.0;
const HEAD: f32 = 32.0;
const ROW: f32 = 48.0;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let list = if st.downloads.is_empty() { 110.0 } else { st.downloads.len() as f32 * ROW };
    // So many rows at once, and the others by the wheel.
    (340.0, (PAD * 2.0 + HEAD + 8.0 + list.min(ROW * 8.0)).min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(8.0);
    ui.icon_button(head.cut_right(30.0).center(30.0, 30.0), g::FOLDER, tr("Open folder"), Act::Url(FOLDER.into()));
    head.cut_left(4.0);
    ui.text(tr("Downloads"), head, 14.0, 600, c.text);
    if st.downloads.is_empty() {
        ui.empty(a, g::DOWNLOAD, tr("Nothing here yet"), "");
    } else {
        ui.out.body = Some((a, st.downloads.len() as f32 * ROW));
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for d in &st.downloads {
        let r = a.cut_top(ROW).inset(0.0, 1.0);
        let when = super::home::ago(st, d.when);
        let sub = if d.folder { format!("{} · {when}", tr("Folder")) } else { format!("{} · {when}", bytes(d.bytes)) };
        let s = ui.spot(r, &d.name, 12.0, Act::Url(d.path.clone()));
        s.alt = Act::Open(What::Menu(Menu::File(d.path.clone())));
        s.detail = sub.clone();
        let mut q = r.inset(8.0, 0.0);
        ui.picture(&IconRef::File(d.path.clone()), q.cut_left(30.0).center(28.0, 28.0));
        q.cut_left(10.0);
        ui.text(&d.name, rect(q.x, q.cy() - 18.0, q.w, 19.0), 13.0, 600, c.text);
        ui.text(&sub, rect(q.x, q.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
    }
}

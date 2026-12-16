#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]
//! Rapid Restore: native window that mirrors the web app (dark/light themes, accent and
//! background colors, hexagon texture). All G-code logic lives in lib.rs.
use eframe::egui;
use egui::{Align, Align2, Color32, FontId, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Shape, Stroke, Vec2};
use rapid_restore::*;

// ---------------------------------------------------------------- theme

#[derive(Clone, Copy)]
struct Pal {
    bg: Color32, surface: Color32, border: Color32, divider: Color32, text: Color32, muted: Color32, code: Color32,
    field: Color32, chip_border: Color32,
    accent: Color32, accent_fg: Color32, accent_ink: Color32, accent_edge: Color32, tint: Color32, selected: Color32,
    add: Color32, add_bg: Color32, del: Color32, del_bg: Color32, warn: Color32, warn_bg: Color32,
    seg: Color32, seg_on: Color32, hex_alpha: u8, hex_w: f32,
}

fn hx(s: &str) -> Color32 {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn hsl(h: f32, s: f32, l: f32) -> Color32 {
    let s = s / 100.0;
    let l = l / 100.0;
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        let v = l - a * (-1.0f32).max((k - 3.0).min((9.0 - k).min(1.0)));
        (255.0 * v).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(f(0.0), f(8.0), f(4.0))
}

fn lum(c: Color32) -> f32 {
    let ch = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}
fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn base_pal(dark: bool) -> Pal {
    if dark {
        Pal { bg: hx("#000000"), surface: hx("#171d25"), border: hx("#2a323d"), divider: hx("#232b35"), text: hx("#e8edf3"),
            muted: hx("#9aa5b3"), code: hx("#cbd5e1"), field: hx("#000000"), chip_border: hx("#334050"),
            accent: hx("#fb923c"), accent_fg: hx("#1a0f05"), accent_ink: hx("#fb923c"), accent_edge: hx("#fb923c"),
            tint: hx("#2b1a0c"), selected: hx("#2a1d10"),
            add: hx("#6fd39b"), add_bg: hx("#12301f"), del: hx("#ff9b88"), del_bg: hx("#3a1f1b"), warn: hx("#f0c46b"), warn_bg: hx("#2a2414"),
            seg: hx("#000000"), seg_on: hx("#2a323d"), hex_alpha: 1, hex_w: 0.5 }
    } else {
        Pal { bg: hx("#f5f6f8"), surface: hx("#ffffff"), border: hx("#e5e7eb"), divider: hx("#eef0f3"), text: hx("#111827"),
            muted: hx("#4b5563"), code: hx("#374151"), field: hx("#ffffff"), chip_border: hx("#d1d5db"),
            accent: hx("#f97316"), accent_fg: hx("#1a0f05"), accent_ink: hx("#c2410c"), accent_edge: hx("#f97316"),
            tint: hx("#fff1e6"), selected: hx("#fff4eb"),
            add: hx("#0f6b3a"), add_bg: hx("#e8f7ee"), del: hx("#a3321f"), del_bg: hx("#fbe9e6"), warn: hx("#8a5a00"), warn_bg: hx("#fcf1d9"),
            seg: hx("#f1f3f6"), seg_on: hx("#ffffff"), hex_alpha: 1, hex_w: 1.0 }
    }
}

/// The 12 color-wheel colors: (id, name, hue).
const WHEEL: [(&str, &str, f32); 12] = [
    ("red", "Red", 2.0), ("red-orange", "Red-orange", 16.0), ("orange", "Orange", 30.0), ("yellow-orange", "Yellow-orange", 44.0),
    ("yellow", "Yellow", 56.0), ("yellow-green", "Yellow-green", 84.0), ("green", "Green", 130.0), ("blue-green", "Blue-green", 174.0),
    ("blue", "Blue", 212.0), ("blue-violet", "Blue-violet", 246.0), ("violet", "Violet", 274.0), ("red-violet", "Red-violet", 326.0),
];
const NEUTRALS: [(&str, &str); 3] = [("white", "White"), ("light-grey", "Light grey"), ("charcoal", "Charcoal grey")];

struct Acc { fill: Color32, fg: Color32, ink: Color32, tint: Color32, sel: Color32, edge: Color32 }

/// Accent colors for an id; None means the built-in orange.
fn accent_cols(id: &str, dark: bool) -> Option<Acc> {
    let fixed = |f: &str, fg: &str, ink: &str, tint: &str, sel: &str, edge: &str| Acc { fill: hx(f), fg: hx(fg), ink: hx(ink), tint: hx(tint), sel: hx(sel), edge: hx(edge) };
    match (id, dark) {
        ("white", true) => Some(fixed("#ffffff", "#111827", "#ffffff", "#1c1c1c", "#262626", "#ffffff")),
        ("white", false) => Some(fixed("#ffffff", "#111827", "#4b5563", "#f3f4f6", "#eceef1", "#9ca3af")),
        ("light-grey", true) => Some(fixed("#d1d5db", "#111827", "#d1d5db", "#181b20", "#20242a", "#d1d5db")),
        ("light-grey", false) => Some(fixed("#d1d5db", "#111827", "#4b5563", "#f3f4f6", "#eceef1", "#9ca3af")),
        ("charcoal", true) => Some(fixed("#4b5563", "#ffffff", "#aab2bd", "#14181d", "#1b2128", "#6b7685")),
        ("charcoal", false) => Some(fixed("#374151", "#ffffff", "#374151", "#eef0f3", "#e5e7eb", "#374151")),
        _ => {
            let w = WHEEL.iter().find(|w| w.0 == id)?;
            if id == "orange" { return None; }
            let h = w.2;
            let (s, l) = if dark { (85.0, 64.0) } else { (78.0, 46.0) };
            let fill = hsl(h, s, l);
            let surfs = if dark { [hx("#000000"), hx("#171d25")] } else { [hx("#f5f6f8"), hx("#ffffff")] };
            let mut il = l;
            let mut ink = fill;
            for _ in 0..45 {
                ink = hsl(h, s, il);
                if surfs.iter().all(|b| contrast(ink, *b) >= 4.5) { break; }
                il += if dark { 2.0 } else { -2.0 };
                if il < 8.0 || il > 96.0 { break; }
            }
            let white = hx("#ffffff");
            let dk = hx("#1a0f05");
            let fg = if contrast(fill, white) >= contrast(fill, dk) { white } else { dk };
            Some(Acc { fill, fg, ink, edge: fill,
                tint: if dark { hsl(h, 55.0, 10.0) } else { hsl(h, 100.0, 95.0) },
                sel: if dark { hsl(h, 45.0, 11.0) } else { hsl(h, 100.0, 96.0) } })
        }
    }
}

struct Bgc { surface: Color32, line: Color32, divider: Color32, deep: Color32 }

/// Background (card) colors for an id; None means the default.
fn bg_cols(id: &str, dark: bool) -> Option<Bgc> {
    let neutral = |bg: &str, surf: &str, line: &str| Bgc { surface: hx(surf), line: hx(line), divider: hx(line), deep: hx(bg) };
    match (id, dark) {
        ("white", false) => Some(neutral("#ffffff", "#f5f6f8", "#e5e7eb")),
        ("white", true) => Some(neutral("#262a31", "#343943", "#4b5160")),
        ("light-grey", false) => Some(neutral("#e5e7eb", "#f3f4f6", "#d1d5db")),
        ("light-grey", true) => Some(neutral("#1f2227", "#2a2e35", "#3a404a")),
        ("charcoal", false) => Some(neutral("#c4c8ce", "#e5e7eb", "#a8adb5")),
        ("charcoal", true) => Some(neutral("#121417", "#1b1e23", "#2c313a")),
        _ => {
            let h = WHEEL.iter().find(|w| w.0 == id)?.2;
            if dark {
                Some(Bgc { deep: hsl(h, 55.0, 9.0), surface: hsl(h, 45.0, 15.0), line: hsl(h, 35.0, 24.0), divider: hsl(h, 35.0, 20.0) })
            } else {
                Some(Bgc { deep: hsl(h, 60.0, 90.0), surface: hsl(h, 80.0, 97.0), line: hsl(h, 35.0, 80.0), divider: hsl(h, 40.0, 86.0) })
            }
        }
    }
}

fn make_pal(dark: bool, accent: &str, bg: &str) -> Pal {
    let mut p = base_pal(dark);
    if let Some(a) = accent_cols(accent, dark) {
        p.accent = a.fill; p.accent_fg = a.fg; p.accent_ink = a.ink; p.tint = a.tint; p.selected = a.sel; p.accent_edge = a.edge;
    }
    if let Some(g) = bg_cols(bg, dark) {
        p.surface = g.surface; p.border = g.line; p.divider = g.divider; p.chip_border = g.line;
        p.field = if dark { g.deep } else { g.surface };
        p.seg = if dark { g.deep } else { g.divider };
        p.seg_on = if dark { g.line } else { g.surface };
    }
    p
}

thread_local! { static PAL: std::cell::Cell<Option<Pal>> = const { std::cell::Cell::new(None) }; }
fn pal() -> Pal { PAL.with(|p| p.get()).unwrap_or_else(|| base_pal(true)) }
fn set_pal(p: Pal) { PAL.with(|c| c.set(Some(p))); }

fn apply_theme(ctx: &egui::Context, p: &Pal, dark: bool) {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.surface;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_rounding = Rounding::same(14.0);
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.hyperlink_color = p.accent_ink;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.bg_fill = p.surface;
    v.widgets.inactive.weak_bg_fill = p.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.chip_border);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent_edge);
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent_edge);
    ctx.set_visuals(v);
}

// ---------------------------------------------------------------- app state

struct App {
    e: Engine,
    show_changes: bool,
    show_atc: bool,
    atc_rows: Vec<AtcRow>,
    show_settings: bool,
    show_help: bool,
    m6_lines: Vec<usize>,
    jump_line: Option<usize>,
    scroll_to: Option<usize>,
    status: String,
    fpreset_text: String,
    out_lines: Vec<(String, bool, bool)>,
    rows: Vec<ChangeRow>,
    single_bytes: usize,
    comb_bytes: usize,
    cache_dirty: bool,
    themed: Option<(bool, String, String)>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let s = load_settings();
        let p = make_pal(s.dark, &s.accent, &s.bg);
        set_pal(p);
        apply_theme(&cc.egui_ctx, &p, s.dark);
        let themed = Some((s.dark, s.accent.clone(), s.bg.clone()));
        let mut a = App { e: Engine::new(s), show_changes: false, show_atc: false, atc_rows: vec![], show_settings: false, show_help: false, m6_lines: vec![], jump_line: None, scroll_to: None, status: String::new(),
            fpreset_text: String::new(), out_lines: vec![], rows: vec![], single_bytes: 0, comb_bytes: 0, cache_dirty: true, themed };
        a.e.recompute();
        a
    }

    fn open_files(&mut self) {
        if let Some(paths) = rfd::FileDialog::new().add_filter("G-code", &["nc", "tap", "gcode", "txt", "ngc"]).pick_files() {
            for p in paths { self.load_path(&p); }
            self.e.recompute();
            self.cache_dirty = true;
        }
    }
    fn load_path(&mut self, p: &std::path::Path) {
        if p.is_file() {
            if let Ok(t) = read_text(p) {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.e.add_file(&name, &t, false);
            }
        }
    }
    fn rebuild_cache(&mut self) {
        if self.e.files.is_empty() {
            self.out_lines.clear(); self.m6_lines.clear(); self.jump_line = None; self.rows.clear(); self.single_bytes = 0; self.comb_bytes = 0; self.cache_dirty = false;
            return;
        }
        let single = self.e.out_for(self.e.cur);
        let combined = self.e.atc_files().len() > 1;
        let comb = if combined { self.e.atc_text() } else { String::new() };
        self.rows = self.e.change_rows(self.e.cur);
        self.atc_rows = self.e.atc_rows();
        self.single_bytes = single.len();
        self.comb_bytes = comb.len();
        self.out_lines = self.e.display_marked().into_iter().map(|(l, changed)| {
            let rapid = words(split_line(&l).0).iter().any(|&(c, v)| c == 'G' && v == 0.0);
            (l, rapid, changed)
        }).collect();
        self.m6_lines = self.out_lines.iter().enumerate()
            .filter(|(_, t)| has_m6(&t.0))
            .map(|(i, _)| i).collect();
        self.jump_line = None;
        self.cache_dirty = false;
    }
    fn save_text(&mut self, base: String, text: String) {
        let mut d = rfd::FileDialog::new().set_file_name(format!("{}.nc", base));
        if !self.e.s.save_dir.is_empty() { d = d.set_directory(&self.e.s.save_dir); }
        if let Some(p) = d.save_file() {
            self.status = match std::fs::write(&p, text) {
                Ok(_) => format!("Saved {}", p.display()),
                Err(e) => format!("Could not save: {}", e),
            };
        }
    }
    fn save_single(&mut self) {
        if self.e.files.is_empty() { return; }
        let cur = self.e.cur;
        let base = Engine::rapids_base(&self.e.files[cur].name);
        let text = self.e.out_for(cur);
        self.save_text(base, text);
    }
    /// Save one program straight into the save location from settings (no dialog).
    fn save_to_location(&mut self, i: usize) {
        let base = Engine::rapids_base(&self.e.files[i].name);
        let text = self.e.out_for(i);
        if self.e.s.save_dir.is_empty() { self.save_text(base, text); return; }
        let folder = std::path::PathBuf::from(&self.e.s.save_dir);
        let _ = std::fs::create_dir_all(&folder);
        let p = unique_path(&folder, &base);
        self.status = match std::fs::write(&p, text) {
            Ok(_) => format!("Saved {}", p.display()),
            Err(e) => format!("Could not save: {}", e),
        };
    }
    fn save_combined(&mut self) {
        let base = self.e.atc_base();
        let text = self.e.atc_text();
        self.save_text(base, text);
    }
    fn save_all(&mut self) {
        let todo: Vec<usize> = (0..self.e.files.len()).filter(|&i| self.e.files[i].applied() > 0).collect();
        if todo.is_empty() { return; }
        let skipped = self.e.files.len() - todo.len();
        let mut d = rfd::FileDialog::new();
        if !self.e.s.save_dir.is_empty() { d = d.set_directory(&self.e.s.save_dir); }
        if let Some(folder) = d.pick_folder() {
            let mut saved = 0;
            for i in todo {
                let p = unique_path(&folder, &Engine::rapids_base(&self.e.files[i].name));
                if std::fs::write(&p, self.e.out_for(i)).is_ok() { saved += 1; }
            }
            self.status = format!("Saved {} file{} to {}{}.", saved, if saved == 1 { "" } else { "s" }, folder.display(),
                if skipped > 0 { format!(" ({} with nothing to change skipped)", skipped) } else { String::new() });
        }
    }
}

// ---------------------------------------------------------------- drawing helpers

fn card() -> egui::Frame {
    egui::Frame::none().fill(pal().surface).stroke(Stroke::new(1.0, pal().border)).rounding(Rounding::same(14.0))
}

/// Faint hexagon texture over a card (clipped to it).
fn hex_overlay(p: &egui::Painter, rect: Rect) {
    let p = p.with_clip_rect(rect);
    let r = 14.0f32;
    let dx = 3f32.sqrt() * r;
    let dy = 1.5 * r;
    let stroke = Stroke::new(pal().hex_w, Color32::from_rgba_unmultiplied(156, 163, 175, pal().hex_alpha));
    let cols = (rect.width() / dx) as i32 + 2;
    let rows = (rect.height() / dy) as i32 + 2;
    for j in -1..rows {
        for i in -1..cols {
            let cx = rect.left() + i as f32 * dx + if j.rem_euclid(2) == 1 { dx / 2.0 } else { 0.0 };
            let cy = rect.top() + j as f32 * dy;
            let pts: Vec<Pos2> = (0..6).map(|k| {
                let a = (60.0 * k as f32 + 30.0).to_radians();
                Pos2::new(cx + r * a.cos(), cy + r * a.sin())
            }).collect();
            p.add(Shape::closed_line(pts, stroke));
        }
    }
}

/// The logo: a back-and-forth cutting path on an accent-colored tile.
fn draw_logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(size * 0.26), pal().accent);
    p.rect_stroke(rect, Rounding::same(size * 0.26), Stroke::new(1.0, pal().accent_edge));
    let s = size / 42.0 * 1.8;
    let ox = rect.center().x - 10.7 * s;
    let oy = rect.center().y - 11.0 * s;
    let m = |x: f32, y: f32| Pos2::new(ox + x * s, oy + y * s);
    let arc = |cx: f32, cy: f32, dir: f32, pts: &mut Vec<Pos2>| {
        for t in 0..=8 {
            let a = -std::f32::consts::FRAC_PI_2 + dir * std::f32::consts::PI * t as f32 / 8.0;
            pts.push(m(cx + 2.0 * a.cos(), cy + 2.0 * a.sin()));
        }
    };
    let mut pts = vec![m(4.0, 5.0), m(17.0, 5.0)];
    arc(17.0, 7.0, 1.0, &mut pts);
    pts.push(m(7.0, 9.0));
    arc(7.0, 11.0, -1.0, &mut pts);
    pts.push(m(17.0, 13.0));
    arc(17.0, 15.0, 1.0, &mut pts);
    pts.push(m(5.0, 17.0));
    let w = 1.6 * s;
    p.add(Shape::line(pts, Stroke::new(w, pal().accent_fg)));
    p.circle_filled(m(4.0, 5.0), 1.6 * s, pal().accent_fg);
    p.circle_filled(m(5.0, 17.0), 1.6 * s, pal().accent_fg);
}

fn stat_tile(ui: &mut egui::Ui, width: f32, label: &str, value: &str) {
    let resp = card().inner_margin(Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
        ui.set_width(width - 34.0);
        ui.label(RichText::new(label).size(12.0).color(pal().muted));
        ui.label(RichText::new(value).size(26.0).strong());
    });
    hex_overlay(ui.painter(), resp.response.rect);
}

fn chip(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none().fill(pal().field).stroke(Stroke::new(1.0, pal().chip_border)).rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 2.0)).show(ui, add);
}

/// A preset chip button; `on` paints it in the accent color.
fn chip_button(ui: &mut egui::Ui, text: &str, on: bool) -> egui::Response {
    let p = pal();
    let b = egui::Button::new(RichText::new(text).monospace().color(if on { p.accent_fg } else { p.text }))
        .fill(if on { p.accent } else { p.field })
        .stroke(Stroke::new(1.0, if on { p.accent_edge } else { p.chip_border }))
        .rounding(Rounding::same(6.0));
    ui.add(b)
}

/// A colored note box with a stripe on its left edge.
fn note_box(ui: &mut egui::Ui, text: &str, bg: Color32, edge: Color32) {
    let r = egui::Frame::none().fill(bg).inner_margin(Margin { left: 15.0, right: 12.0, top: 9.0, bottom: 9.0 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(text).size(13.0));
    });
    let rect = r.response.rect;
    ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, edge);
}

const HELP: &[(&str, &[(&str, &str)])] = &[
    ("Getting started", &[
        ("Load programs", "Drop G-code files on the drop area, or click it to browse. You can load several files at once."),
        ("Select a program", "Click anywhere on a program's card in the Programs list. The stats, the notes and the Output all follow the selected program."),
        ("What the program does", "It finds feed moves (G1) that should be rapids and changes them to G0, so the machine stops crawling between cuts. Every change is listed in the Changes view, where you can accept or reject it."),
    ]),
    ("Programs list", &[
        ("Z Value", "The safe retract height used for that file. If Auto Z is enabled this will be auto populated."),
        ("ATC", "Includes these files in the combined program. Programs will be ordered based on the number in the drop down menu (T1 first, T2 2nd etc...). If Detect ATC is enabled then they will automatically be ordered based on the prefix and file name."),
        ("Tool dropdown (T1, T2 ...)", "Sets the file's tool number, which decides its place in the combined file. It is hidden while Detect ATC is on, because the number then comes from the file name."),
        ("Save .nc", "Saves that program straight into the Save Location from settings. The file keeps its name with -Rapids added, for example OP1_first-Rapids.nc, and an existing file is never overwritten (a number is added instead). It only appears for programs whose ATC box is unchecked."),
        ("Use this height for all files", "Gives every loaded file the height currently shown in Retract height. It is hidden while Auto Z is on."),
        ("Clear all files", "Removes every program from the list."),
    ]),
    ("Retract height", &[
        ("Safe retract height (Z)", "The Z height your program retracts to between cuts. Moves along this height are the ones that become rapids. Each file keeps its own height: select the file, then type a value or pick a preset. This card is hidden while Auto Z is on."),
        ("Presets", "Click a preset to use it. Press the x on a preset to delete it, or use Save this height as a preset to keep the current value as a preset for future use."),
    ]),
    ("Stats and notes", &[
        ("Rapids found", "How many move groups in the selected program can become rapids. Each move group can consist of multiple lines."),
        ("Applied", "How many of those are currently accepted. Rejected changes are not counted."),
        ("Lines", "How many lines the program has."),
        ("Warning notes", "Amber boxes that point out things that can affect the result, such as incremental mode (G91) or a safe height that no move reaches."),
        ("Automatic toolchange note", "Shows the order of the files in the combined -ATC file."),
        ("Selected ATC program", "When the selected program has its ATC box checked, the stats and the Output cover the whole combined file. For any other program they cover only that program."),
    ]),
    ("Output", &[
        ("Text", "The program as it will be saved. Lines the program changed are highlighted with the accent color."),
        ("Changes", "Lists every change, with the original line above and the new line below. Changes on neighboring lines are grouped. Untick a change to keep that group as it was (it stays a feed move). Accept all and Reject all tick or untick every change."),
        ("Change types", "Traverse: a feed move along the safe height. Approach: a straight-down Z move from above the safe height to the safe height. Lift: a straight-up Z move out of the cut to the safe height. Clearance Height: a straight-up Z move from the safe height to any higher Z. Retract: a move up to the safe height that also moves in X or Y. It stays a feed move. Follow-up: the line after a rapid. It is restored to a G1."),
        ("ATC", "Only appears when Detect ATC is on. Lists the programs in the order they are joined, with each program's M6 tool change line and the line before it."),
        ("Save as .nc", "Saves the selected program with a Save As window. The suggested name is the original name with -Rapids added."),
        ("Save combined .nc", "Saves all ATC programs as one file named after the first program with -ATC added. It only appears while a program with its ATC box checked is selected."),
        ("Save all as .nc", "Saves every program that has changes, each as its own -Rapids file."),
        ("Combining files", "In the combined file, M30 becomes M05 in every program except the last, each M05 is followed by G04 and the Spindle Ramp Down time, then 3 empty lines, and each S (spindle speed) line is followed by G04 and the Spindle Ramp Up time."),
    ]),
    ("Settings", &[
        ("Default Safe Retract Height", "The height new files start with. A height you choose for a single file overrides it for that file. While Auto Z is on it shows the detected height instead."),
        ("Auto Z", "Uses the Z height each file most often retracts to (where the tool stops after a straight-up feed move) as that file's safe retract height. If two heights are equally common, the lower one is used. A file with no straight-up feed moves uses its most common Z value above 0 instead. The chosen height is shown in green in the list of Z values. While it is on, the Retract height card is hidden. When it is off, the safe retract height is used."),
        ("Detect ATC", "Automatically checks the ATC box for files whose name starts with the ATC Prefix followed by a number, such as OP1_first.nc, and orders them by that number. Turn it off to set tool numbers yourself with the dropdown."),
        ("ATC Prefix", "The letters a file name must start with to be detected as an ATC program. The default is OP."),
        ("Save Location", "The folder the Save .nc buttons write to. It is available in the desktop app."),
        ("Feedrate on Rapids", "Sets an F value on every accepted rapid. Leave it empty (Keep original) to leave feedrates alone. Press Save this feedrate as a preset to keep a value as a chip."),
        ("Spindle Ramp Up Time (ms)", "The G04 pause added after each S line in the combined file."),
        ("Spindle Ramp Down Time (ms)", "The G04 pause added after each M05 in the combined file."),
    ]),
    ("What is never changed", &[
        ("Left alone", "G28, G30 and G53 machine moves, canned cycles, moves in incremental mode (G91), moves that use A, B or C axes, and the Fusion personal-use comment lines, which are removed from the output."),
    ]),
];

fn big_button(ui: &mut egui::Ui, label: &str, sub: &str, enabled: bool) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(176.0, 60.0), Sense::click());
    let mut fill = p.accent;
    if enabled && resp.hovered() { fill = fill.gamma_multiply(0.88); }
    if !enabled { fill = fill.gamma_multiply(0.45); }
    let fg = if enabled { p.accent_fg } else { p.accent_fg.gamma_multiply(0.6) };
    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    ui.painter().rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0, p.accent_edge));
    ui.painter().text(rect.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, label, FontId::proportional(15.0), fg);
    ui.painter().text(rect.center() + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, sub, FontId::proportional(13.0), fg);
    enabled && resp.clicked()
}

/// A round color swatch; returns true when clicked.
fn swatch(ui: &mut egui::Ui, fill: Color32, on: bool, name: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let p = pal();
    ui.painter().circle_filled(rect.center(), 12.0, fill);
    ui.painter().circle_stroke(rect.center(), 12.0, Stroke::new(1.0, p.border));
    if on { ui.painter().circle_stroke(rect.center(), 14.0, Stroke::new(2.0, p.text)); }
    resp.on_hover_text(name).clicked()
}

/// Unique Z values above 0 with how often each appears, largest first.
fn z_values(lines: &[String]) -> Vec<(f64, usize)> {
    let mut m: Vec<(f64, usize)> = vec![];
    for l in lines {
        for (c, v) in words(split_line(l).0) {
            if c == 'Z' && v > 0.0 {
                if let Some(e) = m.iter_mut().find(|e| (e.0 - v).abs() < 1e-4) { e.1 += 1; } else { m.push((v, 1)); }
            }
        }
    }
    m.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    m
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(pal().muted));
}

// ---------------------------------------------------------------- the app

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let mut dirty = false;
        let mut save_one: Option<usize> = None;
        let key = (self.e.s.dark, self.e.s.accent.clone(), self.e.s.bg.clone());
        if self.themed.as_ref() != Some(&key) {
            let p = make_pal(key.0, &key.1, &key.2);
            set_pal(p);
            apply_theme(ctx, &p, key.0);
            self.themed = Some(key);
        }

        // Files dropped anywhere on the window
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            for p in dropped { self.load_path(&p); }
            dirty = true;
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        // ---- top bar
        egui::TopBottomPanel::top("top")
            .frame(egui::Frame::none().fill(pal().bg).inner_margin(Margin { left: 24.0, right: 24.0, top: 24.0, bottom: 0.0 }))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let resp = card().inner_margin(Margin::symmetric(24.0, 9.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(42.0);
                    ui.horizontal(|ui| {
                        draw_logo(ui, 42.0);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new("Rapid Restore").size(17.0).strong());
                            ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).size(12.0).color(pal().muted));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let b = egui::Button::new(RichText::new("\u{2699}").size(20.0).color(pal().muted))
                                .min_size(Vec2::splat(40.0)).rounding(Rounding::same(10.0));
                            if ui.add(b).on_hover_text("Settings").clicked() { self.show_settings = !self.show_settings; }
                            let hb = egui::Button::new(RichText::new("?").size(20.0).strong().color(pal().muted))
                                .min_size(Vec2::splat(40.0)).rounding(Rounding::same(10.0));
                            if ui.add(hb).on_hover_text("Help").clicked() { self.show_help = !self.show_help; }
                        });
                    });
                });
                hex_overlay(ui.painter(), resp.response.rect);
            });

        // ---- left column
        egui::SidePanel::left("files").exact_width(364.0).resizable(false)
            .frame(egui::Frame::none().fill(pal().bg).inner_margin(Margin { left: 24.0, right: 0.0, top: 24.0, bottom: 0.0 }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    // drop zone
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 140.0), Sense::click());
                    let fill = if hovering { pal().accent.gamma_multiply(0.45) } else if resp.hovered() { pal().tint.gamma_multiply(1.4) } else { pal().tint };
                    let p = ui.painter();
                    p.rect_filled(rect, Rounding::same(14.0), fill);
                    let r = rect.shrink(1.0);
                    let st = Stroke::new(2.0, pal().accent_edge);
                    for (a, b) in [(r.left_top(), r.right_top()), (r.right_top(), r.right_bottom()), (r.right_bottom(), r.left_bottom()), (r.left_bottom(), r.left_top())] {
                        p.extend(Shape::dashed_line(&[a, b], st, 9.0, 6.0));
                    }
                    p.text(rect.center() - Vec2::new(0.0, 34.0), Align2::CENTER_CENTER, "\u{2B07}", FontId::proportional(30.0), pal().accent_ink);
                    p.text(rect.center() + Vec2::new(0.0, 4.0), Align2::CENTER_CENTER, "Drop G-code files here", FontId::proportional(16.0), pal().accent_ink);
                    p.text(rect.center() + Vec2::new(0.0, 28.0), Align2::CENTER_CENTER, "or click to browse", FontId::proportional(13.0), pal().muted);
                    hex_overlay(ui.painter(), rect);
                    if resp.clicked() { self.open_files(); }
                    ui.add_space(16.0);

                    // programs card
                    let n = self.e.files.len();
                    let auto_z = self.e.s.auto_z;
                    let default_safe = self.e.s.default_safe;
                    let mut select: Option<usize> = None;
                    let mut remove: Option<usize> = None;
                    let mut use_for_all = false;
                    let mut clear_all = false;
                    let outer = card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::Frame::none().inner_margin(Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("PROGRAMS").size(13.0).strong().color(pal().muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{} file{}", n, if n == 1 { "" } else { "s" })).size(13.0).color(pal().muted));
                                });
                            });
                        });
                        let y = ui.cursor().top();
                        ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, pal().divider));
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if n == 0 {
                            ui.add_space(14.0);
                            ui.horizontal(|ui| { ui.add_space(16.0); ui.label(RichText::new("No files loaded yet.").color(pal().muted)); });
                            ui.add_space(14.0);
                        }
                        for i in 0..n {
                            let sel = self.e.cur == i || (self.e.files[self.e.cur].tc && self.e.files[i].tc);
                            let fr = egui::Frame::none()
                                .fill(if sel { pal().selected } else { Color32::TRANSPARENT })
                                .inner_margin(Margin::symmetric(16.0, 12.0));
                            // whole card selects the program; registered before the child widgets so they keep their own clicks
                            let rid = ui.id().with(("frow", i));
                            let bg = ui.ctx().data(|d| d.get_temp::<Rect>(rid)).map(|pr| ui.interact(pr, rid, Sense::click()));
                            let resp = fr.show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let mut name = RichText::new(self.e.files[i].name.clone());
                                    if sel { name = name.strong(); }
                                    if ui.add(egui::Label::new(name).sense(Sense::click())).clicked() { select = Some(i); }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("\u{00D7}").on_hover_text("Remove").clicked() { remove = Some(i); }
                                        chip(ui, |ui| {
                                            let z = self.e.base_safe(&self.e.files[i]).map(fmt_z).unwrap_or_else(|| "?".into());
                                            ui.label(RichText::new(format!("Z {}", z)).monospace().size(12.0).color(pal().code));
                                        });
                                    });
                                });
                                if let Some(d) = &self.e.files[i].desc {
                                    ui.label(RichText::new(d.clone()).monospace().size(12.0).color(pal().muted));
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut self.e.files[i].tc, "ATC").changed() { dirty = true; }
                                    if !self.e.files[i].tc {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.add(egui::Button::new(RichText::new("Save .nc").size(12.0).strong().color(pal().accent_fg)).fill(pal().accent).stroke(Stroke::new(1.0, pal().accent_edge))).clicked() { save_one = Some(i); }
                                        });
                                    }
                                    if self.e.files[i].tc && !self.e.s.detect_atc {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            egui::ComboBox::from_id_salt(("tool", i))
                                                .selected_text(format!("T{}", self.e.files[i].tool)).width(60.0)
                                                .show_ui(ui, |ui| {
                                                    for t in 1..=30u32 {
                                                        if ui.selectable_value(&mut self.e.files[i].tool, t, format!("T{}", t)).changed() { dirty = true; }
                                                    }
                                                });
                                        });
                                    }
                                });
                            });
                            let r = resp.response.rect;
                            ui.ctx().data_mut(|d| d.insert_temp(rid, r));
                            if let Some(b) = bg { if b.clicked() { select = Some(i); } if b.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); } }
                            if sel { ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, pal().accent_edge); }
                            ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, pal().divider));
                        }
                        if n > 1 {
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                if !auto_z {
                                    if ui.link("Use this height for all files").clicked() { use_for_all = true; }
                                    ui.label(RichText::new("\u{00B7}").color(pal().muted));
                                }
                                if ui.link("Clear all files").clicked() { clear_all = true; }
                            });
                            ui.add_space(12.0);
                        }
                    });
                    hex_overlay(ui.painter(), outer.response.rect);
                    if clear_all {
                        self.e.files.clear();
                        self.e.cur = 0;
                        self.status.clear();
                        dirty = true;
                    } else if let Some(i) = remove {
                        self.e.files.remove(i);
                        if self.e.cur >= self.e.files.len() { self.e.cur = self.e.files.len().saturating_sub(1); }
                        dirty = true;
                    } else if let Some(i) = select {
                        if self.e.cur != i { self.e.cur = i; self.cache_dirty = true; }
                    }
                    if use_for_all && !self.e.files.is_empty() {
                        let v = self.e.base_safe(&self.e.files[self.e.cur]).unwrap_or(default_safe);
                        for f in self.e.files.iter_mut() { f.manual = Some(v); f.custom = true; }
                        self.status = format!("Set Z {} on all {} files.", fmt_z(v), self.e.files.len());
                        dirty = true;
                    }
                    ui.add_space(16.0);

                    // retract height card
                    let has_file = !self.e.files.is_empty();
                    let cur = self.e.cur;
                    let cur_val: f64 = if has_file { self.e.base_safe(&self.e.files[cur]).unwrap_or(default_safe) } else { default_safe };
                    let mut v = cur_val;
                    let enabled = has_file && !auto_z;
                    let mut presets = self.e.s.presets.clone();
                    presets.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let already = presets.iter().any(|p| (p - cur_val).abs() < 1e-9);
                    let mut changed = false;
                    let mut pick_preset: Option<f64> = None;
                    let mut rm_preset: Option<f64> = None;
                    let mut save_preset = false;
                    if !auto_z {
                    let rc = card().inner_margin(Margin::same(16.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("RETRACT HEIGHT").size(13.0).strong().color(pal().muted));
                        ui.add_space(12.0);
                        ui.label(RichText::new("Safe retract height (Z)").strong());
                        ui.add_space(6.0);
                        if ui.add_enabled(enabled, egui::DragValue::new(&mut v).speed(0.1).min_decimals(1).max_decimals(4)).changed() { changed = true; }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            for p in &presets {
                                let on = (p - cur_val).abs() < 1e-9;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if ui.add_enabled_ui(enabled, |ui| chip_button(ui, &fmt_z(*p), on)).inner.clicked() { pick_preset = Some(*p); }
                                    if ui.small_button("\u{00D7}").on_hover_text("Remove preset").clicked() { rm_preset = Some(*p); }
                                });
                            }
                        });
                        ui.add_space(8.0);
                        if ui.add_enabled(enabled && !already, egui::Button::new("Save this height as a preset")).clicked() { save_preset = true; }
                        ui.add_space(8.0);
                        hint(ui, "Each loaded file keeps its own height: pick a file, then type a value or choose a preset. Presets are kept on this computer.");
                    });
                    hex_overlay(ui.painter(), rc.response.rect);
                    }
                    ui.add_space(24.0);
                    if has_file {
                        if changed { let f = &mut self.e.files[cur]; f.manual = Some(v); f.custom = true; dirty = true; }
                        if let Some(p) = pick_preset { let f = &mut self.e.files[cur]; f.manual = Some(p); f.custom = true; dirty = true; }
                    }
                    if let Some(p) = rm_preset { self.e.s.presets.retain(|x| (x - p).abs() >= 1e-9); save_settings(&self.e.s); }
                    if save_preset && !already { self.e.s.presets.push(cur_val); save_settings(&self.e.s); self.status = format!("Saved {} as a preset.", fmt_z(cur_val)); }
                });
            });

        // ---- right column
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal().bg).inner_margin(Margin { left: 24.0, right: 24.0, top: 24.0, bottom: 24.0 }))
            .show(ctx, |ui| {
                let has_file = !self.e.files.is_empty();
                let (found, applied, _saved, lines) = self.e.stats();
                let w = (ui.available_width() - 24.0) / 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    stat_tile(ui, w, "Rapids found", &found.to_string());
                    stat_tile(ui, w, "Applied", &applied.to_string());
                    stat_tile(ui, w, "Lines", &lines.to_string());
                });
                ui.add_space(16.0);

                // notes
                if has_file {
                    let note = self.e.atc_note();
                    let notes = self.e.files[self.e.cur].notes.clone();
                    for n in &notes { note_box(ui, n, pal().warn_bg, pal().warn); ui.add_space(8.0); }
                    if !note.is_empty() { note_box(ui, &note, pal().surface, pal().accent_edge); ui.add_space(8.0); }
                }
                if !self.status.is_empty() {
                    ui.label(RichText::new(self.status.clone()).size(13.0).color(pal().muted));
                    ui.add_space(8.0);
                }

                if self.cache_dirty { self.rebuild_cache(); }
                let show_comb = self.e.show_combined();
                let can_save = has_file && !self.e.files[self.e.cur].cands.is_empty();
                let any_applied = self.e.files.iter().any(|f| f.applied() > 0);
                let single_name = if has_file { format!("{}.nc", Engine::rapids_base(&self.e.files[self.e.cur].name)) } else { String::new() };
                let file_name = if show_comb { format!("{}.nc", self.e.atc_base()) } else { single_name };
                let kb_single = format!("{:.1} KB", self.single_bytes as f64 / 1024.0);
                let kb_comb = format!("{:.1} KB", self.comb_bytes as f64 / 1024.0);
                let multi = self.e.files.len() > 1;
                let mut accept_all = false;
                let mut reject_all = false;
                let mut do_single = false;
                let mut do_combined = false;
                let mut do_all = false;

                let h = ui.available_height();
                let outer = card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(h - 2.0);
                    // header
                    egui::Frame::none().inner_margin(Margin::symmetric(16.0, 10.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("OUTPUT").size(13.0).strong().color(pal().muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                egui::Frame::none().fill(pal().seg).rounding(Rounding::same(8.0)).inner_margin(Margin::same(3.0)).show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if !self.e.s.detect_atc { self.show_atc = false; }
                                    if self.e.s.detect_atc && ui.selectable_label(self.show_atc, "ATC").clicked() { self.show_atc = true; self.show_changes = false; }
                                    if ui.selectable_label(self.show_changes && !self.show_atc, "Changes").clicked() { self.show_changes = true; self.show_atc = false; }
                                    if ui.selectable_label(!self.show_changes && !self.show_atc, "Text").clicked() { self.show_changes = false; self.show_atc = false; }
                                });
                                if !self.show_changes && !self.show_atc && has_file && !self.m6_lines.is_empty()
                                    && ui.small_button("Next M6").on_hover_text("Jump to the next M6 / M06 tool change").clicked() {
                                    let cur = self.jump_line.map_or(-1, |l| l as i64);
                                    let next = self.m6_lines.iter().copied().find(|&l| l as i64 > cur).unwrap_or(self.m6_lines[0]);
                                    self.jump_line = Some(next);
                                    self.scroll_to = Some(next);
                                }
                                if !self.show_changes && !self.show_atc && has_file && !self.m6_lines.is_empty()
                                    && ui.small_button("Prev M6").on_hover_text("Jump to the previous M6 / M06 tool change").clicked() {
                                    let cur = self.jump_line.map_or(i64::MAX, |l| l as i64);
                                    let prev = self.m6_lines.iter().copied().rev().find(|&l| (l as i64) < cur).unwrap_or(*self.m6_lines.last().unwrap());
                                    self.jump_line = Some(prev);
                                    self.scroll_to = Some(prev);
                                }
                                if self.show_changes && !self.show_atc && has_file {
                                    if ui.small_button("Reject all").clicked() { reject_all = true; }
                                    if ui.small_button("Accept all").clicked() { accept_all = true; }
                                }
                            });
                        });
                    });
                    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, pal().divider));

                    let footer_h = 92.0;
                    let body_h = (ui.available_height() - footer_h).max(80.0);
                    ui.allocate_ui(Vec2::new(ui.available_width(), body_h), |ui| {
                        if !has_file {
                            ui.add_space(14.0);
                            ui.horizontal(|ui| { ui.add_space(16.0); ui.label(RichText::new("Load a program to see the output.").color(pal().muted)); });
                        } else if self.show_atc {
                            if self.atc_rows.len() < 2 {
                                ui.add_space(14.0);
                                let msg = if self.atc_rows.is_empty() { "Load two or more programs whose names start with the ATC prefix (OP1, OP2 ...) to see the tool-change order." }
                                    else { "Check at least one more file to build the combined -ATC file." };
                                ui.horizontal(|ui| { ui.add_space(16.0); ui.label(RichText::new(msg).color(pal().muted)); });
                            } else {
                                egui::ScrollArea::vertical().id_salt("atc").auto_shrink([false, false]).show(ui, |ui| {
                                    for (k, r) in self.atc_rows.iter().enumerate() {
                                        if k > 0 { ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, pal().divider)); }
                                        ui.add_space(10.0);
                                        ui.horizontal(|ui| {
                                            ui.add_space(16.0);
                                            ui.allocate_ui(Vec2::new(64.0, 18.0), |ui| ui.label(RichText::new(format!("#{} T{}", r.pos, r.tool)).monospace().size(12.0).color(pal().accent_ink)));
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new(&r.name).monospace().size(13.0).strong().color(pal().text));
                                                if r.m6.is_empty() {
                                                    ui.label(RichText::new("No M6 tool-change line in this file").monospace().size(12.0).color(pal().muted));
                                                } else {
                                                    if !r.prev.is_empty() {
                                                        let (pr, _) = ui.allocate_exact_size(Vec2::new((ui.available_width() - 16.0).max(40.0), 22.0), Sense::hover());
                                                        ui.painter().with_clip_rect(pr).text(pr.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, &r.prev, FontId::monospace(13.0), pal().code);
                                                    }
                                                    let (rect, _) = ui.allocate_exact_size(Vec2::new((ui.available_width() - 16.0).max(40.0), 22.0), Sense::hover());
                                                    ui.painter().rect_filled(rect, Rounding::same(3.0), pal().accent.gamma_multiply(0.2));
                                                    ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, pal().accent_edge);
                                                    ui.painter().text(rect.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, &r.m6, FontId::monospace(13.0), pal().text);
                                                }
                                            });
                                        });
                                        ui.add_space(12.0);
                                    }
                                });
                            }
                        } else if self.show_changes {
                            let cur = self.e.cur;
                            let rows = std::mem::take(&mut self.rows);
                            if rows.is_empty() {
                                ui.add_space(14.0);
                                ui.horizontal(|ui| { ui.add_space(16.0); ui.label(RichText::new("No rapids to add at this height.").color(pal().muted)); });
                            } else {
                                let rejected = self.e.files[cur].rejected.clone();
                                let mut toggles: Vec<(usize, bool)> = vec![];
                                let row_h = 62.0;
                                let gap_h = 16.0;
                                // top edge of every row; a new group (line numbers not in sequence) gets extra space above it
                                let mut tops: Vec<f32> = Vec::with_capacity(rows.len());
                                let mut y = 0.0f32;
                                for (n, r) in rows.iter().enumerate() {
                                    if n > 0 && r.i != rows[n - 1].i + 1 { y += gap_h; }
                                    tops.push(y);
                                    y += row_h;
                                }
                                let total = y;
                                egui::ScrollArea::vertical().id_salt("changes").auto_shrink([false, false])
                                    .show_viewport(ui, |ui, vp| {
                                        let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), total), Sense::hover());
                                        for (n, c) in rows.iter().enumerate() {
                                            let top = tops[n];
                                            if top + row_h < vp.min.y || top > vp.max.y { continue; }
                                            let rect = Rect::from_min_size(area.min + Vec2::new(0.0, top), Vec2::new(area.width(), row_h));
                                            let off = c.cand && rejected.contains(&c.i);
                                            if c.cand {
                                                let mut on = !off;
                                                let cb = Rect::from_min_size(rect.min + Vec2::new(8.0, 8.0), Vec2::new(24.0, 22.0));
                                                if ui.put(cb, egui::Checkbox::without_text(&mut on)).changed() { toggles.push((c.i, on)); }
                                            }
                                            let p = ui.painter().with_clip_rect(rect);
                                            // line number sits in its own column, right-aligned; the text starts after it
                                            let num_right = 152.0;
                                            let text_x = 164.0;
                                            let b = Rect::from_min_size(rect.min + Vec2::new(text_x, 6.0), Vec2::new((rect.width() - text_x - 12.0).max(40.0), 24.0));
                                            let a = Rect::from_min_size(rect.min + Vec2::new(text_x, 32.0), Vec2::new(b.width(), 24.0));
                                            p.text(rect.min + Vec2::new(num_right, 18.0), Align2::RIGHT_CENTER, format!("Line {}", c.i + 1), FontId::monospace(12.0), pal().muted);
                                            p.text(rect.min + Vec2::new(num_right, 44.0), Align2::RIGHT_CENTER, c.kind.to_uppercase(), FontId::monospace(11.0), pal().accent_ink);
                                            p.rect_filled(b, Rounding::same(3.0), if off { Color32::TRANSPARENT } else { pal().del_bg });
                                            p.with_clip_rect(b).text(b.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, c.before.trim_end(), FontId::monospace(13.0), if off { pal().muted } else { pal().del });
                                            if off {
                                                p.with_clip_rect(a).text(a.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, "Kept as a feed move", FontId::monospace(13.0), pal().muted);
                                            } else {
                                                p.rect_filled(a, Rounding::same(3.0), pal().add_bg);
                                                p.with_clip_rect(a).text(a.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, c.after.trim_end(), FontId::monospace(13.0), pal().add);
                                            }
                                            let same_group = rows.get(n + 1).map_or(false, |nx| nx.i == c.i + 1);
                                            if same_group { p.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, pal().divider)); }
                                        }
                                    });
                                self.rows = rows;
                                for (i, on) in toggles {
                                    if on { self.e.files[cur].rejected.remove(&i); } else { self.e.files[cur].rejected.insert(i); }
                                    dirty = true;
                                }
                            }
                        } else {
                            let row_h = 20.0;
                            let total = self.out_lines.len();
                            let mut sa = egui::ScrollArea::vertical().id_salt("text").auto_shrink([false, false]);
                            if let Some(r) = self.scroll_to.take() { sa = sa.vertical_scroll_offset((r as f32 * row_h - 120.0).max(0.0)); }
                            let jump = self.jump_line;
                            sa.show_rows(ui, row_h, total, |ui, range| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    for idx in range {
                                        let (txt, _, ch) = &self.out_lines[idx];
                                        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
                                        if *ch {
                                            ui.painter().rect_filled(rect, 0.0, pal().accent.gamma_multiply(0.2));
                                            ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, pal().accent_edge);
                                        }
                                        if jump == Some(idx) {
                                            ui.painter().rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(2.0, pal().accent_edge));
                                        }
                                        ui.painter().text(rect.left_center() + Vec2::new(16.0, 0.0), Align2::LEFT_CENTER, txt,
                                            FontId::monospace(13.0), if *ch { pal().text } else { pal().code });
                                    }
                                });
                        }
                    });

                    // footer
                    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, pal().divider));
                    egui::Frame::none().inner_margin(Margin::symmetric(16.0, 14.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if has_file {
                                let label = if show_comb { "Combined file:" } else { "Output file:" };
                                ui.label(RichText::new(label).size(13.0).color(pal().muted));
                                ui.label(RichText::new(file_name.clone()).monospace().size(13.0));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if show_comb && big_button(ui, "Save combined .nc", &kb_comb, has_file) { do_combined = true; }
                                if big_button(ui, "Save as .nc", &kb_single, can_save) { do_single = true; }
                                if multi && ui.add_enabled(any_applied, egui::Button::new("Save all as .nc").min_size(Vec2::new(130.0, 44.0))).clicked() { do_all = true; }
                            });
                        });
                    });
                });
                hex_overlay(ui.painter(), outer.response.rect);

                if has_file {
                    let cur = self.e.cur;
                    if accept_all { self.e.files[cur].rejected.clear(); dirty = true; }
                    if reject_all {
                        let all: Vec<usize> = self.e.files[cur].cands.iter().map(|c| c.i).collect();
                        for i in all { self.e.files[cur].rejected.insert(i); }
                        dirty = true;
                    }
                }
                if let Some(i) = save_one { self.save_to_location(i); }
                if do_combined { self.save_combined(); }
                if do_single { self.save_single(); }
                if do_all { self.save_all(); }
            });

        // ---- settings window
        if self.show_help {
            let mut open = true;
            egui::Window::new("Help").open(&mut open).default_width(560.0).default_height(560.0).show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (title, items) in HELP {
                        ui.add_space(10.0);
                        ui.label(RichText::new(title.to_uppercase()).size(12.0).strong().color(pal().accent_ink));
                        for (term, text) in items.iter() {
                            ui.add_space(6.0);
                            if *title == "Programs list" && *term == "ATC" {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(*term).strong());
                                    let mut on = true;
                                    ui.checkbox(&mut on, "ATC");
                                });
                            } else if *term == "Z Value" {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(*term).strong());
                                    chip(ui, |ui| { ui.label(RichText::new("Z 5.0").monospace().size(12.0).color(pal().code)); });
                                });
                            } else {
                                ui.label(RichText::new(*term).strong());
                            }
                            ui.label(RichText::new(*text).color(pal().code));
                        }
                    }
                });
            });
            self.show_help = open;
        }

        if self.show_settings {
            let mut open = true;
            let dark = self.e.s.dark;
            let zlist = if self.e.s.auto_z && !self.e.files.is_empty() {
                Some((self.e.files[self.e.cur].name.clone(), z_values(&self.e.files[self.e.cur].lines)))
            } else { None };
            let auto_cur = if self.e.files.is_empty() { None } else { self.e.files[self.e.cur].auto };
            egui::Window::new("Settings").open(&mut open).default_width(420.0).show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(620.0).show(ui, |ui| {
                    let s = &mut self.e.s;
                    ui.label("Default Safe Retract Height");
                    if s.auto_z {
                        let mut shown = auto_cur.unwrap_or(0.0);
                        ui.add_enabled(false, egui::DragValue::new(&mut shown).min_decimals(1).max_decimals(4));
                    } else if ui.add(egui::DragValue::new(&mut s.default_safe).speed(0.1).min_decimals(1).max_decimals(4)).changed() { dirty = true; }
                    hint(ui, "New files start at this height. Picking a preset or typing a height for a file overrides it for that file.");
                    ui.add_space(12.0);

                    if ui.checkbox(&mut s.auto_z, "Auto Z").changed() { dirty = true; }
                    if let Some((name, zs)) = &zlist {
                        let best = auto_cur;
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(RichText::new(format!("Z values above 0 in {}:", name)).size(12.0).color(pal().muted));
                            if zs.is_empty() { ui.label(RichText::new("none found").size(12.0).color(pal().muted)); }
                            for (v, n) in zs {
                                let mut t = RichText::new(fmt_z(*v)).size(12.0);
                                if best.map_or(false, |b| (b - *v).abs() < 1e-4) { t = t.strong().color(pal().add); } else { t = t.color(pal().muted); }
                                ui.label(t).on_hover_text(format!("{} time{}", n, if *n == 1 { "" } else { "s" }));
                            }
                        });
                    }
                    hint(ui, "Use autodetected Z value as Safe Retract Height. The Z the tool most often retracts to (a straight-up feed move) is chosen.");
                    ui.add_space(12.0);

                    if ui.checkbox(&mut s.detect_atc, "Detect ATC").changed() {
                        if s.detect_atc { dirty = true; }
                        save_settings(s);
                    }
                    hint(ui, "Automatically orders files whose name starts with the ATC Prefix listed below by the number that follows. OP1 for example.");
                    ui.add_space(12.0);

                    ui.label("ATC Prefix");
                    ui.text_edit_singleline(&mut s.atc_prefix);
                    ui.add_space(12.0);

                    ui.label("Save Location");
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut s.save_dir);
                        if ui.button("Choose folder\u{2026}").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() { s.save_dir = p.display().to_string(); }
                        }
                    });
                    ui.add_space(12.0);

                    ui.label("Feedrate on Rapids");
                    if ui.add(egui::TextEdit::singleline(&mut s.rapid_f).hint_text("Keep original")).changed() { dirty = true; }
                    let cur_f = s.rapid_f.trim().parse::<f64>().ok().filter(|v| *v > 0.0);
                    let mut fp = s.fpresets.clone();
                    fp.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let mut set_f: Option<String> = None;
                    let mut rm_f: Option<f64> = None;
                    ui.horizontal_wrapped(|ui| {
                        if chip_button(ui, "Keep original", cur_f.is_none()).clicked() { set_f = Some(String::new()); }
                        for v in &fp {
                            let on = cur_f.map(|c| (c - v).abs() < 1e-9).unwrap_or(false);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if chip_button(ui, &num(*v), on).clicked() { set_f = Some(num(*v)); }
                                if ui.small_button("\u{00D7}").on_hover_text("Remove preset").clicked() { rm_f = Some(*v); }
                            });
                        }
                    });
                    let can_save_f = cur_f.map(|c| !fp.iter().any(|p| (p - c).abs() < 1e-9)).unwrap_or(false);
                    if ui.add_enabled(can_save_f, egui::Button::new("Save this feedrate as a preset")).clicked() {
                        if let Some(c) = cur_f { s.fpresets.push(c); }
                    }
                    if let Some(t) = set_f { s.rapid_f = t; dirty = true; }
                    if let Some(v) = rm_f { s.fpresets.retain(|x| (x - v).abs() >= 1e-9); }
                    ui.add_space(12.0);

                    ui.label("Spindle Ramp Up Time (ms)");
                    if ui.add(egui::DragValue::new(&mut s.ramp_up).speed(10.0)).changed() { self.cache_dirty = true; }
                    ui.add_space(12.0);
                    ui.label("Spindle Ramp Down Time (ms)");
                    if ui.add(egui::DragValue::new(&mut s.ramp_down).speed(10.0)).changed() { self.cache_dirty = true; }
                    ui.add_space(12.0);

                    if ui.checkbox(&mut s.manual_tc, "Manual Tool Change").changed() { self.cache_dirty = true; save_settings(s); }
                    ui.add_space(12.0);
                    if s.manual_tc {
                        ui.label("Tool Pickup Location");
                        if ui.add(egui::TextEdit::singleline(&mut s.pickup_loc).desired_width(f32::INFINITY)).changed() { self.cache_dirty = true; save_settings(s); }
                        ui.add_space(12.0);
                        ui.label("Signal G-code");
                        ui.add(egui::TextEdit::singleline(&mut s.signal_gcode).desired_width(f32::INFINITY));
                        ui.add_space(12.0);
                    }

                    ui.label(RichText::new("Accent color").strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                        for (id, name, _) in WHEEL.iter().map(|w| (w.0, w.1, w.2)).chain(NEUTRALS.iter().map(|n| (n.0, n.1, 0.0))) {
                            let fill = accent_cols(id, dark).map(|a| a.fill).unwrap_or_else(|| base_pal(dark).accent);
                            if swatch(ui, fill, s.accent == id, name) { s.accent = id.to_string(); }
                        }
                    });
                    ui.add_space(12.0);

                    ui.label(RichText::new("Background color").strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                        let fill = base_pal(dark).surface;
                        if swatch(ui, fill, s.bg == "default", "Default") { s.bg = "default".into(); }
                        for (id, name, _) in WHEEL.iter().map(|w| (w.0, w.1, w.2)).chain(NEUTRALS.iter().map(|n| (n.0, n.1, 0.0))) {
                            let fill = bg_cols(id, dark).map(|g| g.surface).unwrap_or(fill);
                            if swatch(ui, fill, s.bg == id, name) { s.bg = id.to_string(); }
                        }
                    });
                    ui.add_space(12.0);

                    ui.label(RichText::new("Mode").strong());
                    ui.horizontal(|ui| { ui.selectable_value(&mut s.dark, true, "Dark"); ui.selectable_value(&mut s.dark, false, "Light"); });
                    ui.add_space(14.0);
                    ui.hyperlink_to("Rapid Restore on GitHub", "https://github.com/jass-on/Rapid-Restore");
                });
            });
            if !open { save_settings(&self.e.s); }
            self.show_settings = open;
        }

        if dirty { self.e.recompute(); self.cache_dirty = true; }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1314.0, 800.0]).with_min_inner_size([980.0, 640.0]).with_title("Rapid Restore"),
        ..Default::default()
    };
    eframe::run_native("Rapid Restore", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

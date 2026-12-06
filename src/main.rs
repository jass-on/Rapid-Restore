#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]
//! Rapid Restore: native window following the dark design (black, charcoal cards,
//! orange accent, hexagon texture). All G-code logic lives in lib.rs.
use eframe::egui;
use egui::{Align, Align2, Color32, FontId, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Shape, Stroke, Vec2};
use rapid_restore::*;

#[derive(Clone, Copy)]
struct Pal { bg: Color32, surface: Color32, border: Color32, divider: Color32, text: Color32, muted: Color32, code: Color32,
    accent: Color32, accent_tint: Color32, selected: Color32, chip_border: Color32, green_bg: Color32, green_fg: Color32, ink: Color32, hex_alpha: u8 }
const fn c(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }
const DARK: Pal = Pal { bg: c(0,0,0), surface: c(0x17,0x1d,0x25), border: c(0x2a,0x32,0x3d), divider: c(0x23,0x2b,0x35), text: c(0xe8,0xed,0xf3),
    muted: c(0x9a,0xa5,0xb3), code: c(0xcb,0xd5,0xe1), accent: c(0xfb,0x92,0x3c), accent_tint: c(0x2b,0x1a,0x0c), selected: c(0x2a,0x1d,0x10),
    chip_border: c(0x33,0x40,0x50), green_bg: c(0x12,0x30,0x1f), green_fg: c(0x6f,0xd3,0x9b), ink: c(0x1a,0x0f,0x05), hex_alpha: 8 };
const LIGHT: Pal = Pal { bg: c(0xf5,0xf6,0xf8), surface: c(0xff,0xff,0xff), border: c(0xe5,0xe7,0xeb), divider: c(0xee,0xf0,0xf3), text: c(0x11,0x18,0x27),
    muted: c(0x4b,0x55,0x63), code: c(0x37,0x41,0x51), accent: c(0xf9,0x73,0x16), accent_tint: c(0xff,0xf1,0xe6), selected: c(0xff,0xf4,0xeb),
    chip_border: c(0xd1,0xd5,0xdb), green_bg: c(0xe8,0xf7,0xee), green_fg: c(0x0f,0x6b,0x3a), ink: c(0x1a,0x0f,0x05), hex_alpha: 14 };
thread_local! { static PAL: std::cell::Cell<Pal> = const { std::cell::Cell::new(DARK) }; }
fn pal() -> Pal { PAL.with(|p| p.get()) }
fn set_pal(dark: bool) { PAL.with(|p| p.set(if dark { DARK } else { LIGHT })); }

struct App {
    e: Engine,
    show_changes: bool,
    show_settings: bool,
    status: String,
    preset_text: String,
    out_lines: Vec<(String, bool)>,
    out_bytes: usize,
    cache_dirty: bool,
    themed: Option<bool>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        set_pal(load_settings().dark);
        apply_theme(&cc.egui_ctx, load_settings().dark);
        let mut a = App { e: Engine::new(load_settings()), show_changes: false, show_settings: false,
            status: String::new(), preset_text: String::new(), out_lines: vec![], out_bytes: 0, cache_dirty: true, themed: None };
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
        let text = self.e.display_text();
        self.out_bytes = text.len();
        self.out_lines = text.lines().map(|l| {
            let rapid = words(split_line(l).0).iter().any(|&(c, v)| c == 'G' && v == 0.0);
            (l.to_string(), rapid)
        }).collect();
        self.cache_dirty = false;
    }
    fn save(&mut self) {
        let combined = self.e.atc_files().len() > 1;
        let base = if combined { self.e.atc_base() } else { Engine::rapids_base(&self.e.files[self.e.cur].name) };
        let mut d = rfd::FileDialog::new().set_file_name(format!("{}.nc", base));
        if !self.e.s.save_dir.is_empty() { d = d.set_directory(&self.e.s.save_dir); }
        if let Some(p) = d.save_file() {
            match std::fs::write(&p, self.e.display_text()) {
                Ok(_) => self.status = format!("Saved {}", p.display()),
                Err(e) => self.status = format!("Save failed: {}", e),
            }
        }
    }
}

fn apply_theme(ctx: &egui::Context, dark: bool) {
    set_pal(dark);
    let p = pal();
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.extreme_bg_color = if dark { p.bg } else { p.surface };
    v.faint_bg_color = p.surface;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_rounding = Rounding::same(14.0);
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.hyperlink_color = p.accent;
    v.widgets.inactive.bg_fill = p.surface;
    v.widgets.inactive.weak_bg_fill = p.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.chip_border);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    ctx.set_visuals(v);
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
    let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(156, 163, 175, pal().hex_alpha));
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

/// The logo: a back-and-forth cutting path on an orange tile.
fn draw_logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(size * 0.26), pal().accent);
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
    p.add(Shape::line(pts, Stroke::new(w, pal().ink)));
    p.circle_filled(m(4.0, 5.0), 1.6 * s, pal().ink);
    p.circle_filled(m(5.0, 17.0), 1.6 * s, pal().ink);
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
    egui::Frame::none().fill(pal().bg).stroke(Stroke::new(1.0, pal().chip_border)).rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 2.0)).show(ui, add);
}

// ---------------------------------------------------------------- the app

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let mut dirty = false;
        if self.themed != Some(self.e.s.dark) { apply_theme(ctx, self.e.s.dark); self.themed = Some(self.e.s.dark); }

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
                        });
                    });
                });
                hex_overlay(ui.painter(), resp.response.rect);
            });

        // ---- left column
        egui::SidePanel::left("files").exact_width(364.0).resizable(false)
            .frame(egui::Frame::none().fill(pal().bg).inner_margin(Margin { left: 24.0, right: 0.0, top: 24.0, bottom: 24.0 }))
            .show(ctx, |ui| {
                // drop zone
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 140.0), Sense::click());
                let fill = if hovering { pal().accent.gamma_multiply(0.45) } else if resp.hovered() { pal().accent_tint.gamma_multiply(1.6) } else { pal().accent_tint };
                let p = ui.painter();
                p.rect_filled(rect, Rounding::same(14.0), fill);
                let r = rect.shrink(1.0);
                let st = Stroke::new(2.0, pal().accent);
                for (a, b) in [(r.left_top(), r.right_top()), (r.right_top(), r.right_bottom()), (r.right_bottom(), r.left_bottom()), (r.left_bottom(), r.left_top())] {
                    p.extend(Shape::dashed_line(&[a, b], st, 9.0, 6.0));
                }
                p.text(rect.center() - Vec2::new(0.0, 34.0), Align2::CENTER_CENTER, "\u{2B07}", FontId::proportional(30.0), pal().accent);
                p.text(rect.center() + Vec2::new(0.0, 4.0), Align2::CENTER_CENTER, "Drop G-code files here", FontId::proportional(16.0), pal().accent);
                p.text(rect.center() + Vec2::new(0.0, 28.0), Align2::CENTER_CENTER, "or click to browse", FontId::proportional(13.0), pal().muted);
                hex_overlay(ui.painter(), rect);
                if resp.clicked() { self.open_files(); }
                ui.add_space(16.0);

                // programs card
                let h = ui.available_height();
                let n = self.e.files.len();
                let auto_z = self.e.s.auto_z;
                let default_safe = self.e.s.default_safe;
                let mut select: Option<usize> = None;
                let mut remove: Option<usize> = None;
                let outer = card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(h - 2.0);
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
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for i in 0..n {
                            let sel = self.e.cur == i;
                            let fr = egui::Frame::none()
                                .fill(if sel { pal().selected } else { Color32::TRANSPARENT })
                                .inner_margin(Margin::symmetric(16.0, 12.0));
                            let resp = fr.show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let name = RichText::new(self.e.files[i].name.clone()).strong();
                                    if ui.add(egui::Label::new(name).sense(Sense::click())).clicked() { select = Some(i); }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("\u{00D7}").on_hover_text("Remove").clicked() { remove = Some(i); }
                                        chip(ui, |ui| {
                                            if auto_z {
                                                let z = self.e.files[i].auto.map(fmt_z).unwrap_or_else(|| "?".into());
                                                ui.label(RichText::new(format!("Z {}", z)).monospace().size(12.0).color(pal().code));
                                            } else {
                                                let f = &mut self.e.files[i];
                                                let mut v = f.manual.unwrap_or(default_safe);
                                                if ui.add(egui::DragValue::new(&mut v).speed(0.1).prefix("Z ").fixed_decimals(1)).changed() {
                                                    f.manual = Some(v);
                                                    f.custom = true;
                                                    dirty = true;
                                                }
                                            }
                                        });
                                    });
                                });
                                if let Some(d) = &self.e.files[i].desc {
                                    ui.label(RichText::new(d.clone()).monospace().size(12.0).color(pal().muted));
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut self.e.files[i].tc, "ATC").changed() { dirty = true; }
                                    if self.e.files[i].tc {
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
                            if sel { ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, pal().accent); }
                            ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, pal().divider));
                        }
                        if n == 0 {
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                if ui.link("Load the example program").clicked() {
                                    self.e.add_file("example.nc", SAMPLE, true);
                                    dirty = true;
                                }
                            });
                        }
                    });
                });
                hex_overlay(ui.painter(), outer.response.rect);
                if let Some(i) = remove {
                    self.e.files.remove(i);
                    if self.e.cur >= self.e.files.len() { self.e.cur = self.e.files.len().saturating_sub(1); }
                    dirty = true;
                } else if let Some(i) = select {
                    if self.e.cur != i { self.e.cur = i; self.cache_dirty = true; }
                }
            });

        // ---- right column
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal().bg).inner_margin(Margin { left: 24.0, right: 24.0, top: 24.0, bottom: 24.0 }))
            .show(ctx, |ui| {
                if self.e.files.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Drop one or more G-code files to begin.").color(pal().muted));
                    return;
                }
                let (found, applied, saved, lines) = self.e.stats();
                let w = (ui.available_width() - 36.0) / 4.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    stat_tile(ui, w, "Rapids found", &found.to_string());
                    stat_tile(ui, w, "Applied", &applied.to_string());
                    stat_tile(ui, w, "Time saved", &saved);
                    stat_tile(ui, w, "Lines", &lines.to_string());
                });
                ui.add_space(16.0);

                let note = self.e.atc_note();
                if !note.is_empty() { ui.label(RichText::new(note).size(12.0).color(pal().muted)); ui.add_space(8.0); }
                for n in &self.e.files[self.e.cur].notes { ui.label(RichText::new(n.clone()).size(12.0).color(pal().muted)); }

                if self.cache_dirty { self.rebuild_cache(); }
                let combined = self.e.atc_files().len() > 1;
                let file_name = if combined { format!("{}.nc", self.e.atc_base()) } else { format!("{}.nc", Engine::rapids_base(&self.e.files[self.e.cur].name)) };
                let kb = format!("{:.1} KB", self.out_bytes as f64 / 1024.0);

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
                                egui::Frame::none().fill(pal().bg).rounding(Rounding::same(8.0)).inner_margin(Margin::same(3.0)).show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if ui.selectable_label(self.show_changes, "Changes").clicked() { self.show_changes = true; }
                                    if ui.selectable_label(!self.show_changes, "Text").clicked() { self.show_changes = false; }
                                });
                            });
                        });
                    });
                    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, pal().divider));

                    let footer_h = 92.0;
                    let body_h = (ui.available_height() - footer_h).max(80.0);
                    ui.allocate_ui(Vec2::new(ui.available_width(), body_h), |ui| {
                        if self.show_changes {
                            let cur = self.e.cur;
                            egui::ScrollArea::vertical().id_salt("changes").auto_shrink([false, false]).show(ui, |ui| {
                                let cands = self.e.files[cur].cands.clone();
                                if cands.is_empty() { ui.add_space(10.0); ui.label(RichText::new("No rapids to add at this height.").color(pal().muted)); }
                                for c in cands {
                                    let mut on = !self.e.files[cur].rejected.contains(&c.i);
                                    ui.horizontal(|ui| {
                                        ui.add_space(12.0);
                                        let label = format!("Line {}  {}   {}  \u{2192}  {}", c.i + 1, c.kind, c.before.trim(), c.after.trim());
                                        if ui.checkbox(&mut on, RichText::new(label).monospace().size(12.0).color(pal().code)).changed() {
                                            if on { self.e.files[cur].rejected.remove(&c.i); } else { self.e.files[cur].rejected.insert(c.i); }
                                            dirty = true;
                                        }
                                    });
                                }
                            });
                        } else {
                            let row_h = 20.0;
                            let total = self.out_lines.len();
                            egui::ScrollArea::vertical().id_salt("text").auto_shrink([false, false])
                                .show_rows(ui, row_h, total, |ui, range| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    for idx in range {
                                        let (txt, hi) = &self.out_lines[idx];
                                        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
                                        if *hi { ui.painter().rect_filled(rect, 0.0, pal().green_bg); }
                                        ui.painter().text(rect.left_center() + Vec2::new(16.0, 0.0), Align2::LEFT_CENTER, txt,
                                            FontId::monospace(13.0), if *hi { pal().green_fg } else { pal().code });
                                    }
                                });
                        }
                    });

                    // footer
                    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, pal().divider));
                    egui::Frame::none().inner_margin(Margin::symmetric(16.0, 14.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let label = if combined { "Combined file:" } else { "Output file:" };
                            ui.label(RichText::new(label).size(13.0).color(pal().muted));
                            ui.label(RichText::new(file_name).monospace().size(13.0));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(176.0, 60.0), Sense::click());
                                let fill = if resp.hovered() { pal().accent.gamma_multiply(0.88) } else { pal().accent };
                                ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
                                ui.painter().text(rect.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, "Save as .nc", FontId::proportional(15.0), pal().ink);
                                ui.painter().text(rect.center() + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, kb, FontId::proportional(13.0), pal().ink.gamma_multiply(1.0));
                                if resp.clicked() { self.save(); }
                            });
                        });
                    });
                });
                hex_overlay(ui.painter(), outer.response.rect);
            });

        // ---- settings window
        if self.show_settings {
            let mut open = true;
            egui::Window::new("Settings").open(&mut open).default_width(380.0).show(ctx, |ui| {
                let s = &mut self.e.s;
                ui.horizontal(|ui| { ui.label("Default Safe Retract Height"); if ui.add(egui::DragValue::new(&mut s.default_safe).speed(0.1)).changed() { dirty = true; } });
                if ui.checkbox(&mut s.auto_z, "Auto Z").on_hover_text("Use autodetected Z value as Safe Retract Height.").changed() { dirty = true; }
                ui.horizontal(|ui| { ui.label("Theme"); ui.selectable_value(&mut s.dark, true, "Dark"); ui.selectable_value(&mut s.dark, false, "Light"); });
                ui.checkbox(&mut s.detect_atc, "Detect ATC");
                ui.horizontal(|ui| { ui.label("ATC Prefix"); ui.text_edit_singleline(&mut s.atc_prefix); });
                ui.horizontal(|ui| { ui.label("Feedrate on rapids (F, optional)"); if ui.text_edit_singleline(&mut s.rapid_f).changed() { dirty = true; } });
                ui.horizontal(|ui| { ui.label("Spindle Ramp Up Time (ms)"); if ui.add(egui::DragValue::new(&mut s.ramp_up)).changed() { self.cache_dirty = true; } });
                ui.horizontal(|ui| { ui.label("Spindle Ramp Down Time (ms)"); if ui.add(egui::DragValue::new(&mut s.ramp_down)).changed() { self.cache_dirty = true; } });
                ui.horizontal(|ui| { ui.label("Save Location"); ui.text_edit_singleline(&mut s.save_dir); });
                if ui.button("Choose folder\u{2026}").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() { s.save_dir = p.display().to_string(); }
                }
                ui.horizontal(|ui| {
                    ui.label("Add height preset");
                    ui.text_edit_singleline(&mut self.preset_text);
                    if ui.button("Add").clicked() {
                        if let Ok(v) = self.preset_text.trim().parse::<f64>() { if !s.presets.contains(&v) { s.presets.push(v); } self.preset_text.clear(); }
                    }
                });
            });
            if !open { save_settings(&self.e.s); }
            self.show_settings = open;
        }

        if dirty { self.e.recompute(); self.cache_dirty = true; }
        if !self.status.is_empty() {
            egui::TopBottomPanel::bottom("status").frame(egui::Frame::none().fill(pal().bg).inner_margin(Margin::symmetric(24.0, 6.0)))
                .show(ctx, |ui| { ui.label(RichText::new(&self.status).size(12.0).color(pal().muted)); });
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1314.0, 760.0]).with_min_inner_size([980.0, 620.0]).with_title("Rapid Restore"),
        ..Default::default()
    };
    eframe::run_native("Rapid Restore", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

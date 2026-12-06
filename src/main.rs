#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]
//! Rapid Restore GUI (egui). Logic lives in lib.rs.
use eframe::egui;
use rapid_restore::*;

struct App {
    e: Engine,
    show_changes: bool,
    show_settings: bool,
    status: String,
    preset_text: String,
}

impl App {
    fn new() -> App {
        let mut a = App { e: Engine::new(load_settings()), show_changes: false, show_settings: false,
                          status: String::new(), preset_text: String::new() };
        a.e.recompute();
        a
    }
    fn open_files(&mut self) {
        if let Some(paths) = rfd::FileDialog::new().add_filter("G-code", &["nc", "tap", "gcode", "txt", "ngc"]).pick_files() {
            for p in paths {
                if let Ok(t) = read_text(&p) {
                    let name = p.file_name().unwrap().to_string_lossy().to_string();
                    self.e.add_file(&name, &t, false);
                }
            }
            self.e.recompute();
        }
    }
    fn save(&mut self, text: String, base: String) {
        let mut d = rfd::FileDialog::new().set_file_name(format!("{}.nc", base));
        if !self.e.s.save_dir.is_empty() { d = d.set_directory(&self.e.s.save_dir); }
        if let Some(p) = d.save_file() {
            match std::fs::write(&p, text) { Ok(_) => self.status = format!("Saved {}", p.display()), Err(e) => self.status = format!("Save failed: {}", e) }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        ctx.set_visuals(if self.e.s.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
        let mut dirty = false;

        // Files dropped anywhere on the window
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            for p in dropped {
                if p.is_file() {
                    if let Ok(t) = read_text(&p) {
                        let name = p.file_name().unwrap().to_string_lossy().to_string();
                        self.e.add_file(&name, &t, false);
                    }
                }
            }
            dirty = true;
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Rapid Restore");
                ui.label("Restoring rapid movements and adding ATC functionality.");
                if ui.button("\u{2699} Settings").clicked() { self.show_settings = !self.show_settings; }
            });
        });

        egui::SidePanel::left("files").min_width(320.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Programs");
                if ui.button("Open\u{2026}").clicked() { self.open_files(); }
                if ui.button("Clear").clicked() { self.e.files.clear(); self.e.cur = 0; }
            });
            ui.add_space(6.0);
            // Drag and drop field
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 120.0), egui::Sense::click());
            let accent = egui::Color32::from_rgb(29, 79, 184);
            let fill = if hovering { accent.gamma_multiply(0.30) } else if resp.hovered() { accent.gamma_multiply(0.18) } else { accent.gamma_multiply(0.08) };
            ui.painter().rect_filled(rect, 8.0, fill);
            ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(2.5, accent));
            ui.painter().text(rect.center() - egui::vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, "\u{2B07}", egui::FontId::proportional(34.0), accent);
            ui.painter().text(rect.center() + egui::vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, "DROP G-CODE FILES HERE", egui::FontId::proportional(17.0), accent);
            ui.painter().text(rect.center() + egui::vec2(0.0, 40.0), egui::Align2::CENTER_CENTER, "or click to browse", egui::FontId::proportional(13.0), ui.visuals().weak_text_color());
            if resp.clicked() { self.open_files(); }
            ui.separator();
            let n = self.e.files.len();
            for i in 0..n {
                let (name, label_extra) = { let f = &self.e.files[i]; (f.name.clone(), if self.e.s.auto_z { f.auto.map(|z| format!("Autodetected Z: {}", fmt_z(z))) } else { None }) };
                ui.horizontal(|ui| {
                    if ui.selectable_label(self.e.cur == i, &name).clicked() { self.e.cur = i; }
                    if ui.checkbox(&mut self.e.files[i].tc, "ATC").changed() { dirty = true; }
                    if self.e.files[i].tc {
                        egui::ComboBox::from_id_salt(("tool", i)).selected_text(format!("T{}", self.e.files[i].tool)).show_ui(ui, |ui| {
                            for t in 1..=30u32 { if ui.selectable_value(&mut self.e.files[i].tool, t, format!("T{}", t)).changed() { dirty = true; } }
                        });
                    }
                });
                if let Some(l) = label_extra { ui.colored_label(egui::Color32::from_rgb(40, 160, 70), l); }
                if !self.e.s.auto_z {
                    ui.horizontal(|ui| {
                        ui.label("Safe retract Z");
                        let f = &mut self.e.files[i];
                        let mut v = f.manual.unwrap_or(self.e.s.default_safe);
                        if ui.add(egui::DragValue::new(&mut v).speed(0.1)).changed() { f.manual = Some(v); f.custom = true; dirty = true; }
                        for p in self.e.s.presets.clone() {
                            if ui.small_button(num(p)).clicked() { let f = &mut self.e.files[i]; f.manual = Some(p); f.custom = true; dirty = true; }
                        }
                    });
                }
                ui.separator();
            }
            if self.e.files.is_empty() {
                if ui.button("Open G-code files\u{2026}").clicked() { self.open_files(); }
                if ui.button("Load example").clicked() { self.e.add_file("example.nc", SAMPLE, true); dirty = true; }
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.e.files.is_empty() { ui.label("Open a program to begin."); return; }
            let (found, applied, saved, lines) = self.e.stats();
            ui.horizontal(|ui| {
                ui.label(format!("Rapids found: {}", found));
                ui.label(format!("Applied: {}", applied));
                ui.label(format!("Time saved: {}", saved));
                ui.label(format!("Lines: {}", lines));
            });
            let note = self.e.atc_note();
            if !note.is_empty() { ui.label(note); }
            for n in &self.e.files[self.e.cur].notes { ui.label(n); }
            ui.horizontal(|ui| {
                if ui.button("Save as .nc").clicked() {
                    let (t, b) = (self.e.display_text(), if self.e.atc_files().len() > 1 { self.e.atc_base() } else { Engine::rapids_base(&self.e.files[self.e.cur].name) });
                    self.save(t, b);
                }
                if ui.button("Copy").clicked() { ctx.copy_text(self.e.display_text()); }
                ui.checkbox(&mut self.show_changes, "Show changes");
            });
            ui.separator();
            if self.show_changes {
                let f = &mut self.e.files[self.e.cur];
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for c in f.cands.clone() {
                        let mut on = !f.rejected.contains(&c.i);
                        if ui.checkbox(&mut on, format!("Line {} {}:  {}  \u{2192}  {}", c.i + 1, c.kind, c.before.trim(), c.after.trim())).changed() {
                            if on { f.rejected.remove(&c.i); } else { f.rejected.insert(c.i); }
                        }
                    }
                });
            } else {
                ui.strong("Output Text");
                let mut text = self.e.display_text();
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut text).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(30));
                });
            }
        });

        if self.show_settings {
            let mut open = true;
            egui::Window::new("Settings").open(&mut open).show(ctx, |ui| {
                let s = &mut self.e.s;
                ui.horizontal(|ui| { ui.label("Default Safe Retract Height"); if ui.add(egui::DragValue::new(&mut s.default_safe).speed(0.1)).changed() { dirty = true; } });
                if ui.checkbox(&mut s.auto_z, "Auto Z").on_hover_text("Use autodetected Z value as Safe Retract Height.").changed() { dirty = true; }
                ui.checkbox(&mut s.detect_atc, "Detect ATC");
                ui.horizontal(|ui| { ui.label("ATC Prefix"); ui.text_edit_singleline(&mut s.atc_prefix); });
                ui.horizontal(|ui| { ui.label("Feed rate on rapids (F, optional)"); if ui.text_edit_singleline(&mut s.rapid_f).changed() { dirty = true; } });
                ui.horizontal(|ui| { ui.label("Spindle Ramp Up Time"); ui.add(egui::DragValue::new(&mut s.ramp_up)); });
                ui.horizontal(|ui| { ui.label("Spindle Ramp Down Time"); ui.add(egui::DragValue::new(&mut s.ramp_down)); });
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
                ui.checkbox(&mut s.dark, "Dark theme");
                save_settings(s);
            });
            self.show_settings = open;
        }

        if dirty { self.e.recompute(); }
        if !self.status.is_empty() {
            egui::TopBottomPanel::bottom("status").show(ctx, |ui| { ui.label(&self.status); });
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]), ..Default::default() };
    eframe::run_native("Rapid Restore", opts, Box::new(|_cc| Ok(Box::new(App::new()))))
}

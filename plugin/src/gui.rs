//! Editor (egui), laid out after the owner's sketch (2026-11-27): a global section on top (mallet, strike position,
//! roll speed / dynamics, distance, dynamic range) and one row per drum (size, pan, pedal, low / high).
//! Continuous parameters are knobs (owner: "全部スライダーなのは分かりにくいし場所を取るので、ツマミとかも使って欲しい"):
//! drag up / down (Shift = fine), double-click = default. The GUI only reads and sets parameters.
use crate::{SizeP, TimpaniParams};
use egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;
use nice_plug_egui::NiceEguiApp;
use std::f32::consts::PI;
use std::sync::Arc;

pub struct Gui { pub params: Arc<TimpaniParams>, pub ctx: Option<GuiContext>, pub banner: Option<egui::TextureHandle> }

/// The owner's banner (2026-11-27, made for this plugin), 1440 px wide for 2× screens.
/// height / width of the banner (assets/banner.png is 1440 × 162)
const BANNER_ASPECT: f32 = 162.0 / 1440.0;
const BANNER_PNG: &[u8] = include_bytes!("../assets/banner.png");
fn load_banner(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let dec = png::Decoder::new(std::io::Cursor::new(BANNER_PNG));
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgb => buf[..w * h * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        _ => return None,
    };
    Some(ctx.load_texture("banner", egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), egui::TextureOptions::LINEAR))
}

/// Colours after the owner's mock-up: dark brown to black, gold headings, grey-brown buttons, blue selection.
fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(16, 13, 11);
    v.faint_bg_color = Color32::from_rgba_unmultiplied(255, 240, 220, 10); // every other drum row
    let btn = Color32::from_rgb(68, 59, 52);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(6);
    }
    v.widgets.inactive.weak_bg_fill = btn; v.widgets.inactive.bg_fill = btn;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(88, 77, 68); v.widgets.hovered.bg_fill = Color32::from_rgb(88, 77, 68);
    v.widgets.open.weak_bg_fill = Color32::from_rgb(88, 77, 68);
    v.selection.bg_fill = Color32::from_rgb(20, 100, 170);
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(225, 220, 212);
    v.widgets.inactive.fg_stroke.color = Color32::from_rgb(235, 230, 222);
    ctx.set_visuals(v);
}

thread_local! {
    /// width of a knob's cell while a row spreads its knobs across the window (0 = the knob's own width)
    static KNOB_CELL: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

const ACCENT: Color32 = Color32::from_rgb(214, 170, 92);

/// A name with its keyswitch or CC number after it, smaller and dimmer: "Roll speed|CC19".
fn tagged(label: &str, size: f32, color: Color32, tag_color: Color32) -> egui::text::LayoutJob {
    let (name, tag) = label.split_once('|').unwrap_or((label, ""));
    let mut job = egui::text::LayoutJob::default();
    job.append(name, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(size), color, ..Default::default() });
    if !tag.is_empty() {
        job.append(tag, 4.0, egui::TextFormat { font_id: egui::FontId::proportional((size * 0.8).round()), color: tag_color, valign: egui::Align::Center, ..Default::default() });
    }
    job
}
const TAG: Color32 = Color32::from_rgb(150, 138, 122);

/// A round knob in the look of the owner's reference (grey body, dark pointer dot), with its name above and value below.
/// `snap` maps a normalized value to an allowed one (the pedal: whole semitones). The arc starts at the default
/// (centre for a pan). `label` may carry a tag (see `tagged`).
fn knob<P: Param>(ui: &mut egui::Ui, label: &str, p: &P, setter: &ParamSetter, d: f32, snap: Option<&dyn Fn(f32) -> f32>) {
    knob_t(ui, label, p, setter, d, snap, None)
}

/// `text` replaces the value shown under the knob (with a warning colour when it says the value is limited).
fn knob_t<P: Param>(ui: &mut egui::Ui, label: &str, p: &P, setter: &ParamSetter, d: f32, snap: Option<&dyn Fn(f32) -> f32>, text: Option<(String, bool)>) {
    let w = (d + 30.0).max(68.0).max(KNOB_CELL.with(|c| c.get()));
    ui.allocate_ui_with_layout(Vec2::new(w, d + if label.is_empty() { 30.0 } else { 56.0 }), egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.set_width(w);
        if !label.is_empty() { ui.add(egui::Label::new(tagged(label, 11.5, ui.visuals().text_color(), TAG)).extend()); }
        ui.add_space(if label.is_empty() { 5.0 } else { 7.0 }); // the arc sits outside the knob: keep it clear of the name above and the value below
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(d), Sense::click_and_drag());
        ui.add_space(if label.is_empty() { 2.0 } else { 5.0 });
        let id = resp.id.with("drag");
        if resp.drag_started() {
            setter.begin_set_parameter(p);
            ui.data_mut(|m| m.insert_temp(id, (p.unmodulated_normalized_value(), 0.0f32)));
        }
        if resp.dragged() {
            let fine = ui.input(|i| i.modifiers.shift);
            let (start, acc) = ui.data(|m| m.get_temp::<(f32, f32)>(id)).unwrap_or((p.unmodulated_normalized_value(), 0.0));
            let acc = acc - resp.drag_delta().y * if fine { 0.0012 } else { 0.006 };
            ui.data_mut(|m| m.insert_temp(id, (start, acc)));
            let mut v = (start + acc).clamp(0.0, 1.0);
            if let Some(f) = snap { v = f(v); }
            if (v - p.unmodulated_normalized_value()).abs() > 1e-6 { setter.set_parameter_normalized(p, v); }
        }
        if resp.drag_stopped() { setter.end_set_parameter(p); }
        if resp.double_clicked() {
            setter.begin_set_parameter(p); setter.set_parameter_normalized(p, p.default_normalized_value()); setter.end_set_parameter(p);
        }
        let norm = p.unmodulated_normalized_value();
        let painter = ui.painter_at(rect.expand(5.0));
        let c = rect.center(); let r = d * 0.5;
        let (a0, a1) = (0.75 * PI, 2.25 * PI); // 7:30 to 4:30 o'clock
        let arc = |from: f32, to: f32, col: Color32| {
            let (from, to) = if from <= to { (from, to) } else { (to, from) };
            let n = 32; let pts: Vec<Pos2> = (0..=n).map(|i| { let a = from + (to - from) * i as f32 / n as f32; c + Vec2::new(a.cos(), a.sin()) * (r + 2.5) }).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(2.5, col)));
        };
        arc(a0, a1, Color32::from_gray(60));
        let base = if (p.default_normalized_value() - 0.5).abs() < 1e-3 { 0.5 } else { 0.0 };
        arc(a0 + (a1 - a0) * base, a0 + (a1 - a0) * norm, ACCENT);
        painter.circle_filled(c + Vec2::new(0.0, 1.0), r - 1.0, Color32::from_gray(35));
        painter.circle_filled(c, r - 2.0, Color32::from_gray(150));
        painter.circle_filled(c - Vec2::new(0.0, r * 0.12), r * 0.72, Color32::from_gray(175));
        painter.circle_stroke(c, r - 2.0, Stroke::new(1.0, Color32::from_gray(95)));
        let a = a0 + (a1 - a0) * norm;
        painter.circle_filled(c + Vec2::new(a.cos(), a.sin()) * (r * 0.62), (d * 0.075).max(2.0), Color32::from_gray(25));
        let (txt, warn) = text.unwrap_or_else(|| (p.normalized_value_to_string(norm, true), false));
        let col = if warn { Color32::from_rgb(230, 120, 90) } else if resp.dragged() { ACCENT } else { Color32::LIGHT_GRAY };
        ui.label(RichText::new(txt).size(11.0).color(col));
        resp.on_hover_text("Drag up / down (Shift: fine). Double-click: default.");
    });
}

/// The pedal knob moves in whole semitones (owner 2026-11-27) and stays inside what the drum can play (its range and a
/// semitone each way, as the engine limits it); cents are set on the parameter itself.
const PED_LO: f32 = 36.0; const PED_HI: f32 = 62.0;
fn pedal_limits(size: SizeP) -> (f32, f32) { let (lo, hi) = timpani_core::ensemble::size_range(size.inches()); (lo as f32 - 1.0, hi as f32 + 1.0) }
fn pedal_knob(ui: &mut egui::Ui, p: &FloatParam, size: SizeP, setter: &ParamSetter) {
    let (lo, hi) = pedal_limits(size);
    let snap = move |v: f32| -> f32 { (((PED_LO + (PED_HI - PED_LO) * v).round().clamp(lo, hi) - PED_LO) / (PED_HI - PED_LO)).clamp(0.0, 1.0) };
    let v = p.value();
    // what the drum really plays: the engine keeps the pedal inside the drum's limits
    let text = if v < lo - 1e-3 || v > hi + 1e-3 {
        Some((format!("{} → {}", timpani_core::instrument::note_name(v as f64), timpani_core::instrument::note_name(v.clamp(lo, hi) as f64)), true))
    } else { None };
    knob_t(ui, "", p, setter, 34.0, Some(&snap), text);
}

/// A drop-down of notes (C2 = 36 … C5 = 72) for a Low / High parameter; `cur` is the note in effect.
/// Only the notes the drum can play are offered (its range and the semitone of slack each way, as for the pedal;
/// owner 2026-11-28).
fn note_combo(ui: &mut egui::Ui, id: (&str, usize), p: &IntParam, cur: u8, col: Color32, size: SizeP, setter: &ParamSetter) {
    let (plo, phi) = pedal_limits(size);
    let name = |n: u8| timpani_core::instrument::note_name(n as f64);
    egui::ComboBox::from_id_salt(id).width(52.0).selected_text(RichText::new(name(cur)).color(col)).show_ui(ui, |ui| {
        for v in plo as u8..=phi as u8 {
            if ui.selectable_label(v == cur, name(v)).clicked() && !(v == cur && p.value() != 0) {
                setter.begin_set_parameter(p); setter.set_parameter(p, v as i32); setter.end_set_parameter(p);
            }
        }
    });
}

/// One button per variant of an enum parameter.
fn choice<T: Enum + PartialEq + Copy + Send + Sync + 'static>(ui: &mut egui::Ui, p: &EnumParam<T>, setter: &ParamSetter, names: &[&str]) {
    choice_tips(ui, p, setter, names, &[]);
}

/// `choice` with a hover text per option (an empty or short `tips` leaves the rest without one).
fn choice_tips<T: Enum + PartialEq + Copy + Send + Sync + 'static>(ui: &mut egui::Ui, p: &EnumParam<T>, setter: &ParamSetter, names: &[&str], tips: &[&str]) {
    ui.horizontal(|ui| {
        let cur = p.value().to_index();
        for (i, n) in names.iter().enumerate() {
            let size = egui::TextStyle::Button.resolve(ui.style()).size;
            let mut r = ui.selectable_label(cur == i, tagged(n, size, Color32::PLACEHOLDER, Color32::PLACEHOLDER));
            if let Some(t) = tips.get(i) { r = r.on_hover_text(*t); }
            if r.clicked() && cur != i {
                setter.begin_set_parameter(p); setter.set_parameter(p, T::from_index(i)); setter.end_set_parameter(p);
            }
        }
    });
}

/// A new number of drums (owner 2026-11-28): the sizes from large to small down the rows (5 = 32 … 20, 4 = 32 … 23,
/// 3 = 29 … 23, 2 = 29 + 26, 1 = 26), ranges back to the sizes' defaults, pans to the layout, pedals to mid-range.
fn set_count(p: &TimpaniParams, setter: &ParamSetter, n: i32) {
    let sizes: &[SizeP] = match n {
        5 => &[SizeP::S32, SizeP::S29, SizeP::S26, SizeP::S23, SizeP::S20],
        4 => &[SizeP::S32, SizeP::S29, SizeP::S26, SizeP::S23],
        3 => &[SizeP::S29, SizeP::S26, SizeP::S23],
        2 => &[SizeP::S29, SizeP::S26],
        _ => &[SizeP::S26],
    };
    let pv = [&p.pedal1, &p.pedal2, &p.pedal3, &p.pedal4, &p.pedal5];
    for (k, &sz) in sizes.iter().enumerate() {
        let sl = &p.slots[k];
        setter.begin_set_parameter(&sl.size); setter.set_parameter(&sl.size, sz); setter.end_set_parameter(&sl.size);
        for q in [&sl.lo, &sl.hi] { setter.begin_set_parameter(q); setter.set_parameter(q, 0); setter.end_set_parameter(q); }
        setter.begin_set_parameter(&sl.pan); setter.set_parameter(&sl.pan, 0.0); setter.end_set_parameter(&sl.pan);
        let (lo, hi) = timpani_core::ensemble::size_range(sz.inches());
        let mid = ((lo as f32 + hi as f32) / 2.0).round();
        setter.begin_set_parameter(pv[k]); setter.set_parameter(pv[k], mid); setter.end_set_parameter(pv[k]);
    }
    setter.begin_set_parameter(&p.drums); setter.set_parameter(&p.drums, n); setter.end_set_parameter(&p.drums);
}

#[allow(dead_code)]
fn int_buttons(ui: &mut egui::Ui, p: &IntParam, setter: &ParamSetter, lo: i32, hi: i32) {
    ui.horizontal(|ui| {
        for v in lo..=hi {
            if ui.selectable_label(p.value() == v, v.to_string()).clicked() && p.value() != v {
                setter.begin_set_parameter(p); setter.set_parameter(p, v); setter.end_set_parameter(p);
            }
        }
    });
}

/// Gold heading with a gold underline under the word and a faint line on to the right edge.
fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(2.0);
    let r = ui.label(RichText::new(title).size(17.0).color(ACCENT)).rect;
    let y = r.bottom() + 3.0;
    ui.painter().hline(r.left()..=r.right() + 4.0, y, Stroke::new(1.5, ACCENT));
    ui.painter().hline(r.right() + 14.0..=ui.max_rect().right(), y, Stroke::new(1.0, Color32::from_rgb(90, 72, 50)));
    ui.add_space(10.0);
}

impl NiceEguiApp for Gui {
    fn build(&mut self, egui_ctx: egui::Context, ctx: GuiContext, _frame: &mut nice_plug_egui::Frame) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        style(&egui_ctx);
        self.banner = load_banner(&egui_ctx);
        self.ctx = Some(ctx);
        Ok(())
    }

    fn editor_closed(&mut self) { self.ctx = None; self.banner = None; }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) { self.show(ui); }
}

impl Gui {
    /// One frame. It asks for no further frame by the clock: input makes egui draw, and a value changed from outside
    /// (automation, undo, a loaded state) is reported by nice-plug through the `RepaintNotifier`.
    fn show(&mut self, ui: &mut egui::Ui) {
        let Some(ctx) = self.ctx.as_ref() else { return };
        let setter = ctx.param_setter();
        draw(ui, &self.params, &setter, self.banner.as_ref());
    }
}

/// The whole editor (also run headless by the layout test).
pub fn draw(ui: &mut egui::Ui, p: &TimpaniParams, setter: &ParamSetter, banner: Option<&egui::TextureHandle>) {
    let setter = setter;
    {
        // background: dark brown at the top to black at the bottom
        let full = ui.clip_rect();
        let mut mesh = egui::Mesh::default();
        let (top, bot) = (Color32::from_rgb(36, 28, 22), Color32::from_rgb(10, 9, 8));
        mesh.colored_vertex(full.left_top(), top); mesh.colored_vertex(full.right_top(), top);
        mesh.colored_vertex(full.right_bottom(), bot); mesh.colored_vertex(full.left_bottom(), bot);
        mesh.add_triangle(0, 1, 2); mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
        ui.spacing_mut().item_spacing.y = 6.0;
        egui::ScrollArea::vertical().show(ui, |ui| {
            // the banner across the top, edge to edge, with the version in its corner
            let w = ui.available_width();
            let h = if let Some(t) = banner { let [tw, th] = t.size(); w * th as f32 / tw as f32 } else { w * BANNER_ASPECT };
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            if let Some(t) = banner {
                ui.painter().image(t.id(), rect, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            } else {
                ui.painter().text(rect.left_center() + Vec2::new(18.0, 0.0), egui::Align2::LEFT_CENTER, "Physical Timpani", egui::FontId::proportional(30.0), Color32::from_rgb(240, 232, 215));
            }
            // the version under the banner, at the right edge (owner 2026-11-27)
            ui.painter().text(rect.right_bottom() + Vec2::new(-20.0, 4.0), egui::Align2::RIGHT_TOP, format!("v{}", env!("CARGO_PKG_VERSION")),
                egui::FontId::proportional(11.0), Color32::from_rgb(160, 145, 120));
            egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 2, bottom: 14 }).show(ui, |ui| {

            // ---- global (top of the sketch)
            section(ui, "Playing");
            ui.horizontal(|ui| { ui.label("Mallet"); choice(ui, &p.mallet, setter, &["Soft|(C0)", "Medium|(D0)", "Hard|(E0)", "Wood|(F0)"]); });
            ui.add_space(4.0);
            // top-aligned: knobs with a two-line value or the switch under Distance must not push the others down
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // seven knobs and the divider share the full width (owner: "左に寄っているので、もうちょっと均等に")
                KNOB_CELL.with(|c| c.set(((ui.available_width() - 12.0 - 7.0 * 6.0) / 7.0).max(68.0)));
                knob(ui, "Position|CC20", &p.position, setter, 44.0, None);
                knob(ui, "Hand|CC21", &p.hand, setter, 44.0, None);
                knob(ui, "Roll speed|CC19", &p.roll_speed, setter, 44.0, None);
                knob(ui, "Roll dyn.|CC11", &p.roll_dyn, setter, 44.0, None);
                { let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 112.0), Sense::hover()); ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, Color32::from_rgb(90, 72, 50))); }
                // the "lowers level" switch belongs to Distance: under its knob (owner 2026-11-27)
                ui.vertical(|ui| {
                    knob(ui, "Distance", &p.distance, setter, 44.0, None);
                    let mut b = p.distance_level.value();
                    if ui.checkbox(&mut b, RichText::new("lowers level").size(11.0)).on_hover_text("Distance also lowers the level (1/d)").changed() {
                        setter.begin_set_parameter(&p.distance_level); setter.set_parameter(&p.distance_level, b); setter.end_set_parameter(&p.distance_level);
                    }
                });
                knob(ui, "Dyn. range", &p.dyn_range, setter, 44.0, None);
                knob(ui, "Output", &p.gain, setter, 44.0, None);
                KNOB_CELL.with(|c| c.set(0.0));
            });

            // ---- drums (bottom of the sketch)
            section(ui, "Drums");
            ui.horizontal(|ui| {
                ui.label("Number");
                ui.horizontal(|ui| {
                    for v in 1..=5 {
                        if ui.selectable_label(p.drums.value() == v, v.to_string()).clicked() && p.drums.value() != v { set_count(p, setter, v); }
                    }
                });
                ui.separator();
                ui.label("Mode"); choice(ui, &p.mode, setter, &["Pedal", "Simple"]);
            });
            ui.horizontal(|ui| {
                ui.label("Layout"); choice_tips(ui, &p.layout, setter, &["German", "American"],
                    &["Small drums at the player's left hand (seen from the audience: on the right)",
                      "Small drums at the player's right hand (seen from the audience: on the left)"]);
                if ui.button("Reset pans").on_hover_text("Put every drum back on its layout position").clicked() {
                    for sl in p.slots.iter() { setter.begin_set_parameter(&sl.pan); setter.set_parameter(&sl.pan, 0.0); setter.end_set_parameter(&sl.pan); }
                }
                if ui.button("Reset pedals").on_hover_text("Every pedal to the middle of its drum's range (whole semitone)").clicked() {
                    let pv = [&p.pedal1, &p.pedal2, &p.pedal3, &p.pedal4, &p.pedal5];
                    for (k, sl) in p.slots.iter().enumerate() {
                        let (lo, hi) = timpani_core::ensemble::size_range(sl.size.value().inches());
                        let mid = ((lo as f32 + hi as f32) / 2.0).round();
                        setter.begin_set_parameter(pv[k]); setter.set_parameter(pv[k], mid); setter.end_set_parameter(pv[k]);
                    }
                }
            });
            ui.add_space(4.0);
            let n = p.drums.value().clamp(1, 5) as usize;
            let pedals = [&p.pedal1, &p.pedal2, &p.pedal3, &p.pedal4, &p.pedal5];
            let mut sizes = [26u32; 5]; for k in 0..5 { sizes[k] = p.slots[k].size.value().inches(); }
            let rg = crate::effective_ranges(p, &sizes, n);
            // a drum whose range overlaps another's (or is upside down) is shown in red (owner 2026-11-27)
            let bad = |k: usize| rg[k].0 > rg[k].1 || (0..n).any(|j| j != k && rg[j].0 <= rg[k].1 && rg[k].0 <= rg[j].1);
            let any_bad = (0..n).any(|k| bad(k));
            // spread the columns over the full width: the gaps are set from the grid's natural width of the last frame
            let gid = ui.id().with("drums_natural_w");
            let natural: f32 = ui.data(|m| m.get_temp(gid)).unwrap_or(520.0);
            let gap = ((ui.available_width() - natural) / 5.0).clamp(18.0, 80.0);
            let gr = egui::Grid::new("drums").num_columns(6).striped(true).spacing([gap, 6.0]).show(ui, |ui| {
                for h in ["", "Size", "Pan", "Pedal", "Keys (low – high)", "MIDI ch"] { ui.label(RichText::new(h).color(Color32::GRAY)); }
                ui.end_row();
                for k in 0..n {
                    let sl = &p.slots[k];
                    ui.label(RichText::new(format!("{}", k + 1)).strong().size(16.0));
                    let cur = sl.size.value();
                    egui::ComboBox::from_id_salt(("size", k)).width(64.0).selected_text(format!("{}\"", cur.inches())).show_ui(ui, |ui| {
                        for s in [SizeP::S32, SizeP::S29, SizeP::S26, SizeP::S23, SizeP::S20] {
                            if ui.selectable_label(cur == s, format!("{}\"", s.inches())).clicked() && cur != s {
                                setter.begin_set_parameter(&sl.size); setter.set_parameter(&sl.size, s); setter.end_set_parameter(&sl.size);
                            }
                        }
                    });
                    knob(ui, "", &sl.pan, setter, 34.0, None);
                    pedal_knob(ui, pedals[k], sl.size.value(), setter);
                    ui.horizontal(|ui| {
                        let col = if bad(k) { Color32::from_rgb(230, 90, 70) } else { Color32::LIGHT_GRAY };
                        note_combo(ui, ("lo", k), &sl.lo, rg[k].0, col, sl.size.value(), setter);
                        ui.label("–");
                        note_combo(ui, ("hi", k), &sl.hi, rg[k].1, col, sl.size.value(), setter);
                    });
                    let ch = sl.channel.value();
                    egui::ComboBox::from_id_salt(("ch", k)).width(44.0).selected_text(ch.to_string()).show_ui(ui, |ui| {
                        for v in 1..=16 {
                            if ui.selectable_label(v == ch, v.to_string()).clicked() && v != ch {
                                setter.begin_set_parameter(&sl.channel); setter.set_parameter(&sl.channel, v); setter.end_set_parameter(&sl.channel);
                            }
                        }
                    });
                    ui.end_row();
                }
            });
            let nat = gr.response.rect.width() - 5.0 * gap;
            ui.data_mut(|m| m.insert_temp(gid, nat));
            // the gaps of this frame came from the last frame's width: draw once more until they agree (after the number of
            // drums or a size changed). Nothing else redraws the editor by itself.
            if (nat - natural).abs() > 0.5 { ui.ctx().request_repaint(); }
            if any_bad { ui.label(RichText::new("Ranges in red overlap: a key there goes to the drum on the note's MIDI channel, else the first drum.").color(Color32::from_rgb(230, 90, 70))); }
            ui.horizontal(|ui| {
                ui.label(RichText::new("A strike key goes to the drum whose Low–High holds it (any MIDI channel). Pan: offset from the layout position.")
                    .small().color(Color32::GRAY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.small_button("Reset ranges").on_hover_text("Low–High back to each size's range (overlaps split in the middle)").clicked() {
                    for sl in p.slots.iter() { for q in [&sl.lo, &sl.hi] { setter.begin_set_parameter(q); setter.set_parameter(q, 0); setter.end_set_parameter(q); } }
                } });
            });

            // ---- the rest
            ui.add_space(6.0);
            egui::CollapsingHeader::new("More settings").default_open(cfg!(test) && std::env::var("GUI_MORE").is_ok()).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    // each cell as wide as its name, and the rest of the row shared out equally
                    ui.spacing_mut().item_spacing.x = 0.0;
                    const NAMES: [&str; 8] = ["Pedal speed", "Simple retune", "Cloth mute", "Hand mute|CC64", "Left hand", "Humanize", "Closing accent|CC26", "Roll key hold|C1"];
                    let widths = NAMES.map(|n| ui.painter().layout_job(tagged(n, 11.5, Color32::WHITE, TAG)).size().x);
                    let gap = ((ui.available_width() - widths.iter().sum::<f32>()) / 8.0).max(6.0);
                    let cell = |i: usize| { KNOB_CELL.with(|c| c.set(widths[i] + gap)); NAMES[i] };
                    knob(ui, cell(0), &p.pedal_glide, setter, 36.0, None);
                    knob(ui, cell(1), &p.simple_retune, setter, 36.0, None);
                    knob(ui, cell(2), &p.cloth, setter, 36.0, None);
                    knob(ui, cell(3), &p.hand_mute, setter, 36.0, None);
                    knob(ui, cell(4), &p.left_strength, setter, 36.0, None);
                    knob(ui, cell(5), &p.humanize, setter, 36.0, None);
                    knob(ui, cell(6), &p.accent_range, setter, 36.0, None);
                    knob(ui, cell(7), &p.roll_threshold, setter, 36.0, None);
                    KNOB_CELL.with(|c| c.set(0.0));
                });
            });
        }); });
    }
}

pub const WINDOW: (f32, f32) = (720.0, 850.0);

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::prelude::{ParamPtr, PluginApi};
    struct Fake;
    impl GuiContextInner for Fake {
        fn plugin_api(&self) -> PluginApi { PluginApi::Vst3 }
        unsafe fn raw_begin_set_parameter(&self, _p: ParamPtr) {}
        unsafe fn raw_set_parameter_normalized(&self, p: ParamPtr, v: f32) { unsafe { p._internal_set_normalized_value(v); } }
        unsafe fn raw_end_set_parameter(&self, _p: ParamPtr) {}
        fn get_state(&self) -> nice_plug::prelude::PluginState { unimplemented!() }
        fn set_state(&self, _s: nice_plug::prelude::PluginState) {}
        fn request_restart(&self) {}
    }
    /// Lay the editor out without a window and check nothing runs past the window's width.
    #[test]
    fn editor_fits_the_window() {
        let p = TimpaniParams::default();
        let fake = Fake; let setter = ParamSetter::new(&fake);
        for n in 1..=5 {
            set_count(&p, &setter, n);
            let ctx = egui::Context::default();
            let mut right = 0f32; let mut bottom = 0f32;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(WINDOW.0, WINDOW.1))), ..Default::default() };
                let out = ctx.run_ui(input, |ui| { draw(ui, &p, &setter, None); });
                right = 0.0; bottom = 0.0;
                for cs in &out.shapes {
                    // text and knobs (lines such as separators span the width by design)
                    if !matches!(cs.shape, egui::Shape::Text(_) | egui::Shape::Circle(_) | egui::Shape::Rect(_)) { continue; }
                    let r = cs.shape.visual_bounding_rect(); if r.is_finite() && r.width() < WINDOW.0 - 40.0 && r.top() > WINDOW.0 * BANNER_ASPECT { right = right.max(r.max.x); bottom = bottom.max(r.max.y); }
                }
            }
            println!("{n} drums: content right edge {right:.0} px, bottom {bottom:.0} px (window {} x {})", WINDOW.0, WINDOW.1);
            assert!(right <= WINDOW.0 - 12.0 && bottom <= WINDOW.1, "{n} drums: content runs to {right} x {bottom} px");
            // the default ranges of a new set never overlap and lie inside each drum's limits (owner 2026-11-28)
            let mut sizes = [26u32; 5]; for k in 0..5 { sizes[k] = p.slots[k].size.value().inches(); }
            let rg = crate::effective_ranges(&p, &sizes, n as usize);
            for k in 0..n as usize {
                let (lo, hi) = pedal_limits(p.slots[k].size.value());
                assert!(rg[k].0 as f32 >= lo && rg[k].1 as f32 <= hi && rg[k].0 <= rg[k].1, "{n} drums: drum {k} range {:?}", rg[k]);
                for j in 0..k { assert!(rg[j].1 < rg[k].0 || rg[k].1 < rg[j].0, "{n} drums: drums {j} and {k} overlap {:?} {:?}", rg[j], rg[k]); }
                if k > 0 { assert!(sizes[k] < sizes[k - 1], "{n} drums: sizes not large to small {:?}", &sizes[..n as usize]); }
            }
            println!("{n} drums: {:?} ranges {:?}", &sizes[..n as usize], &rg[..n as usize]);
        }
    }

    /// One frame; returns how long egui is willing to wait for the next one, and what was drawn.
    fn frame(ctx: &egui::Context, g: &mut Gui, time: f64, events: Vec<egui::Event>) -> (std::time::Duration, String) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(WINDOW.0, WINDOW.1))), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| g.show(ui)); out.textures_delta.clear();
        (out.viewport_output[&egui::ViewportId::ROOT].repaint_delay, format!("{:?}", out.shapes.iter().map(|s| &s.shape).collect::<Vec<_>>()))
    }
    /// Draw only the frames egui asks for, until it asks for none; the number of frames and the last picture.
    fn settle(ctx: &egui::Context, g: &mut Gui, time: &mut f64, mut events: Vec<egui::Event>) -> (usize, String) {
        for k in 1..=200 {
            let (d, pic) = frame(ctx, g, *time, std::mem::take(&mut events));
            if d > std::time::Duration::from_secs(5) { return (k, pic); }
            *time += d.as_secs_f64().max(1.0 / 60.0);
        }
        panic!("the editor keeps asking for frames while nothing changes");
    }

    /// While nothing changes the editor asks for no frame; after a click, egui's own frames are enough to show the result.
    #[test]
    fn redraws_only_after_a_change() {
        let p = Arc::new(TimpaniParams::default());
        let fake = Fake; let setter = ParamSetter::new(&fake);
        let ctx = egui::Context::default(); style(&ctx);
        let mut g = Gui { params: p.clone(), ctx: Some(GuiContext::new(Arc::new(Fake))), banner: None };
        let mut t = 0.0;
        let (n, before) = settle(&ctx, &mut g, &mut t, vec![]);
        println!("open: {n} frames");
        // click "Hard" (found by its text), then "3" drums by the parameter, as automation / undo would
        let click = |pos: Pos2, down: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
        let mut at = None;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(WINDOW.0, WINDOW.1))), time: Some(t), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| { draw(ui, &p, &setter, None); }); out.textures_delta.clear();
        for cs in &out.shapes {
            if let egui::Shape::Text(x) = &cs.shape { if x.galley.text() == "Hard(E0)" { at = Some(x.visual_bounding_rect().center()); } }
        }
        let at = at.expect("the Hard button");
        settle(&ctx, &mut g, &mut t, vec![egui::Event::PointerMoved(at)]);
        settle(&ctx, &mut g, &mut t, vec![click(at, true)]);
        settle(&ctx, &mut g, &mut t, vec![click(at, false)]);
        assert!(p.mallet.value() == crate::MalletP::Hard);
        let (n, after) = settle(&ctx, &mut g, &mut t, vec![egui::Event::PointerGone]);
        println!("click: {n} frames after the pointer left");
        assert!(after != before);
        t += 10.0; assert!(frame(&ctx, &mut g, t, vec![]).1 == after, "the click's result was not drawn completely");
        // a change from outside: one notified frame, and the frames it asks for
        for count in [3, 5, 1] {
            set_count(&p, &setter, count);
            let (n, pic) = settle(&ctx, &mut g, &mut t, vec![]);
            println!("{count} drums: {n} frames");
            t += 10.0; assert!(frame(&ctx, &mut g, t, vec![]).1 == pic, "{count} drums: not settled");
        }
    }

    /// GUI_SNAPSHOT=path.png: draw the editor (3 drums, with the banner) into a PNG with a small software rasteriser,
    /// so the layout can be looked at without a host.
    #[test]
    fn snapshot() {
        let Ok(path) = std::env::var("GUI_SNAPSHOT") else { return };
        let p = TimpaniParams::default();
        let fake = Fake; let setter = ParamSetter::new(&fake);
        set_count(&p, &setter, std::env::var("GUI_DRUMS").ok().and_then(|v| v.parse().ok()).unwrap_or(3));
        let ctx = egui::Context::default();
        style(&ctx);
        let banner = load_banner(&ctx);
        let scale = 2.0f32;
        let mut textures: std::collections::HashMap<egui::TextureId, (usize, usize, Vec<Color32>)> = Default::default();
        let mut prims = vec![];
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(WINDOW.0, WINDOW.1))), ..Default::default() };
            ctx.set_pixels_per_point(scale);
            let out = ctx.run_ui(input, |ui| { draw(ui, &p, &setter, banner.as_ref()); });
            let mut out = out; for (id, ds) in std::mem::take(&mut out.textures_delta.set) { for d in ds {
                let (w, h) = (d.image.width(), d.image.height());
                let px: Vec<Color32> = match &d.image { egui::ImageData::Color(c) => c.pixels.clone() };
                let e = textures.entry(id).or_insert((w, h, vec![Color32::TRANSPARENT; w * h]));
                if let Some([x0, y0]) = d.pos {
                    for y in 0..h { for x in 0..w { e.2[(y0 + y) * e.0 + x0 + x] = px[y * w + x]; } }
                } else { *e = (w, h, px); }
            } }
            prims = ctx.tessellate(std::mem::take(&mut out.shapes), scale);
        }
        let (w, h) = ((WINDOW.0 * scale) as usize, (WINDOW.1 * scale) as usize);
        let mut img = vec![[0f32; 3]; w * h];
        for cp in &prims {
            let egui::epaint::Primitive::Mesh(m) = &cp.primitive else { continue };
            let tex = textures.get(&m.texture_id);
            let clip = cp.clip_rect;
            let (cx0, cy0, cx1, cy1) = ((clip.min.x * scale).max(0.0) as i32, (clip.min.y * scale).max(0.0) as i32, (clip.max.x * scale).min(w as f32) as i32, (clip.max.y * scale).min(h as f32) as i32);
            for t in m.indices.chunks(3) {
                let v = [m.vertices[t[0] as usize], m.vertices[t[1] as usize], m.vertices[t[2] as usize]];
                let p: Vec<(f32, f32)> = v.iter().map(|v| (v.pos.x * scale, v.pos.y * scale)).collect();
                let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
                if area.abs() < 1e-6 { continue; }
                let x0 = p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor().max(cx0 as f32) as i32;
                let x1 = p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil().min(cx1 as f32) as i32;
                let y0 = p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor().max(cy0 as f32) as i32;
                let y1 = p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil().min(cy1 as f32) as i32;
                for y in y0..y1 { for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = ((p[1].0 - px) * (p[2].1 - py) - (p[2].0 - px) * (p[1].1 - py)) / area;
                    let w1 = ((p[2].0 - px) * (p[0].1 - py) - (p[0].0 - px) * (p[2].1 - py)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
                    let mut c = [0f32; 4];
                    for k in 0..4 { c[k] = (w0 * v[0].color.to_array()[k] as f32 + w1 * v[1].color.to_array()[k] as f32 + w2 * v[2].color.to_array()[k] as f32) / 255.0; }
                    if let Some((tw, th, tp)) = tex {
                        let u = w0 * v[0].uv.x + w1 * v[1].uv.x + w2 * v[2].uv.x; let vv = w0 * v[0].uv.y + w1 * v[1].uv.y + w2 * v[2].uv.y;
                        let (tx, ty) = (((u * *tw as f32) as usize).min(tw - 1), ((vv * *th as f32) as usize).min(th - 1));
                        let s = tp[ty * tw + tx].to_array();
                        for k in 0..4 { c[k] *= s[k] as f32 / 255.0; }
                    }
                    // premultiplied alpha over
                    let d = &mut img[y as usize * w + x as usize];
                    for k in 0..3 { d[k] = c[k] + d[k] * (1.0 - c[3]); }
                } }
            }
        }
        let f = std::fs::File::create(&path).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb); enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().unwrap();
        let data: Vec<u8> = img.iter().flat_map(|c| c.map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8)).collect();
        wr.write_image_data(&data).unwrap();
    }
}
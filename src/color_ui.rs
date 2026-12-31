use crate::{app::Jdi, raster::Color};
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Swatch {
    pub name: String,
    pub color: Color,
}

impl Swatch {
    fn empty() -> Self {
        Self {
            name: String::new(),
            color: [0; 4],
        }
    }
    fn is_empty(&self) -> bool {
        self.color[3] == 0
    }
}
pub fn load_swatches() -> Vec<Swatch> {
    let mut swatches: Vec<Swatch> = std::fs::read("jdi-swatches.bin")
        .ok()
        .and_then(|b| bincode::deserialize(&b).ok())
        .unwrap_or_default();
    let size = (swatches.len().max(36)).div_ceil(12) * 12;
    swatches.resize_with(size, Swatch::empty);
    swatches
}

fn rgb_to_hsv(c: Color) -> (f32, f32, f32) {
    let [r, g, b] = [c[0], c[1], c[2]].map(|v| v as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, if max == 0.0 { 0.0 } else { d / max }, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Color {
    let h = h.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
        255,
    ]
}

fn color32(c: Color) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn colour_slider(
    ui: &mut egui::Ui,
    size: f32,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - size) * 0.5).max(0.0));
        ui.add_sized([15.0, 18.0], egui::Label::new(label));
        ui.spacing_mut().slider_width = (size - 75.0).max(20.0);
        let changed = ui
            .add(egui::Slider::new(value, range.clone()).show_value(false))
            .changed();
        changed
            | ui.add_sized(
                [42.0, 18.0],
                egui::DragValue::new(value).range(range).speed(0.01),
            )
            .changed()
    })
    .inner
}

impl Jdi {
    pub fn colour_panel(&mut self, ui: &mut egui::Ui) {
        if self.color != self.color_ui_last {
            let (h, s, v) = rgb_to_hsv(self.color);
            if s > 0.0 {
                self.color_hsv[0] = h;
            }
            self.color_hsv[1] = s;
            self.color_hsv[2] = v;
            self.color_ui_last = self.color;
        }
        let [mut hue_value, mut s, mut v] = self.color_hsv;
        let size = ui.available_width().clamp(70.0, 180.0);
        let (rect, response) = ui
            .horizontal(|ui| {
                ui.add_space(((ui.available_width() - size) * 0.5).max(0.0));
                ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag())
            })
            .inner;
        let center = rect.center();
        let radius = size * 0.48;
        let inner = radius * 0.75;
        let painter = ui.painter();
        let mut mesh = egui::Mesh::default();
        for i in 0..96 {
            let a = i as f32 / 96.0 * std::f32::consts::TAU;
            let b = (i + 1) as f32 / 96.0 * std::f32::consts::TAU;
            let index = mesh.vertices.len() as u32;
            for (angle, r, hue) in [
                (a, inner, i as f32 / 96.0),
                (a, radius, i as f32 / 96.0),
                (b, radius, (i + 1) as f32 / 96.0),
                (b, inner, (i + 1) as f32 / 96.0),
            ] {
                mesh.colored_vertex(
                    center + vec2(angle.cos(), angle.sin()) * r,
                    color32(hsv_to_rgb(hue, 1.0, 1.0)),
                );
            }
            mesh.add_triangle(index, index + 1, index + 2);
            mesh.add_triangle(index, index + 2, index + 3);
        }
        painter.add(egui::Shape::mesh(mesh));
        let square = egui::Rect::from_center_size(center, vec2(inner * 1.36, inner * 1.36));
        let mut mesh = egui::Mesh::default();
        for y in 0..16 {
            for x in 0..16 {
                let i = mesh.vertices.len() as u32;
                for (xx, yy) in [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)] {
                    let u = xx as f32 / 16.0;
                    let t = yy as f32 / 16.0;
                    let p = pos2(
                        square.left() + u * square.width(),
                        square.top() + t * square.height(),
                    );
                    mesh.colored_vertex(p, color32(hsv_to_rgb(hue_value, u, 1.0 - t)));
                }
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i, i + 2, i + 3);
            }
        }
        painter.add(egui::Shape::mesh(mesh));
        let hue_angle = hue_value * std::f32::consts::TAU;
        let hp = center + vec2(hue_angle.cos(), hue_angle.sin()) * ((radius + inner) * 0.5);
        painter.circle_stroke(hp, 3.0, Stroke::new(2.0_f32, Color32::BLACK));
        let sp = Pos2::new(
            square.left() + s * square.width(),
            square.top() + (1.0 - v) * square.height(),
        );
        painter.rect_stroke(
            egui::Rect::from_center_size(sp, vec2(5.0, 5.0)),
            0,
            Stroke::new(1.5_f32, Color32::WHITE),
            egui::StrokeKind::Middle,
        );
        let mut changed = false;
        if (response.clicked() || response.dragged())
            && let Some(p) = response.interact_pointer_pos()
        {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
            if square.contains(origin) {
                s = ((p.x - square.left()) / square.width()).clamp(0.0, 1.0);
                v = (1.0 - (p.y - square.top()) / square.height()).clamp(0.0, 1.0);
                changed = true;
            } else if origin.distance(center) >= inner * 0.9 {
                hue_value = (p.y - center.y)
                    .atan2(p.x - center.x)
                    .rem_euclid(std::f32::consts::TAU)
                    / std::f32::consts::TAU;
                changed = true;
            }
        }
        let mut hue = hue_value * 360.0;
        changed |= colour_slider(ui, size, "H", &mut hue, 0.0..=360.0);
        hue_value = hue / 360.0;
        changed |= colour_slider(ui, size, "S", &mut s, 0.0..=1.0);
        changed |= colour_slider(ui, size, "V", &mut v, 0.0..=1.0);
        if changed {
            self.color = hsv_to_rgb(hue_value, s, v);
            self.color_hsv = [hue_value, s, v];
            self.color_ui_last = self.color;
        }
        ui.separator();
        let mut add = false;
        ui.horizontal(|ui| {
            ui.heading("Swatches");
            add = ui.button("+").on_hover_text("Add current colour").clicked();
        });
        if add {
            self.add_swatch();
        }
        let mut remove = None;
        let mut replace = None;
        let mut rename = None;
        let mut target = None;
        let now = ui.input(|i| i.time);
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let down = ui.input(|i| i.pointer.primary_down());
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let tile = ((ui.available_width() - 22.0) / 12.0).clamp(8.0, 28.0);
        let mut rects = Vec::with_capacity(self.swatches.len());
        let mut fill_empty = None;
        for (row, swatches) in self.swatches.chunks(12).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (col, swatch) in swatches.iter().enumerate() {
                    let i = row * 12 + col;
                    let (rect, r) =
                        ui.allocate_exact_size(vec2(tile, tile), Sense::click_and_drag());
                    rects.push(rect);
                    let fill = if swatch.is_empty() {
                        Color32::from_gray(68)
                    } else {
                        color32(swatch.color)
                    };
                    ui.painter().rect_filled(rect, 0, fill);
                    ui.painter().rect_stroke(
                        rect,
                        0,
                        Stroke::new(1.0_f32, Color32::GRAY),
                        egui::StrokeKind::Inside,
                    );
                    if swatch.is_empty() {
                        ui.painter().line_segment(
                            [rect.left_bottom(), rect.right_top()],
                            Stroke::new(1.0_f32, Color32::from_gray(95)),
                        );
                    }
                    if self.swatch_drag == Some(i) {
                        ui.painter()
                            .rect_filled(rect, 0, Color32::from_black_alpha(100));
                    }
                    if pressed && r.hovered() && !swatch.is_empty() {
                        self.swatch_hold = Some((i, now));
                    }
                    if r.clicked() && self.swatch_drag.is_none() {
                        if swatch.is_empty() {
                            fill_empty = Some(i);
                        } else {
                            self.color = swatch.color;
                        }
                    }
                    r.context_menu(|ui| {
                        if !swatch.is_empty() {
                            if ui.button("Name…").clicked() {
                                rename = Some(i);
                                ui.close();
                            }
                            if ui.button("Replace with current colour").clicked() {
                                replace = Some(i);
                                ui.close();
                            }
                            if ui.button("Remove").clicked() {
                                remove = Some(i);
                                ui.close();
                            }
                        } else if ui.button("Add current colour").clicked() {
                            fill_empty = Some(i);
                            ui.close();
                        }
                    });
                    if !swatch.is_empty() {
                        r.on_hover_text(&swatch.name);
                    }
                }
            });
        }
        if let Some((i, started)) = self.swatch_hold {
            if down && now - started >= 0.35 {
                self.swatch_drag = Some(i);
            } else if down {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(
                        (0.35 - (now - started)).max(0.01),
                    ));
            }
        }
        if let Some(i) = self.swatch_drag
            && let Some(pos) = pointer
        {
            target = rects.iter().position(|r| r.contains(pos));
            if let Some(swatch) = self.swatches.get(i) {
                let painter = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("swatch-drag"),
                ));
                let ghost = egui::Rect::from_center_size(pos, vec2(30.0, 30.0));
                painter.rect_filled(ghost, 0, color32(swatch.color));
                painter.rect_stroke(
                    ghost,
                    0,
                    Stroke::new(2.0_f32, Color32::WHITE),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(t) = target {
                ui.painter().rect_stroke(
                    rects[t],
                    0,
                    Stroke::new(2.0_f32, Color32::WHITE),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if !down {
            if let (Some(from), Some(to)) = (self.swatch_drag.take(), target)
                && from != to
                && from < self.swatches.len()
                && to < self.swatches.len()
            {
                self.swatches.swap(from, to);
                self.save_swatches();
            }
            self.swatch_hold = None;
        }
        if let Some(i) = fill_empty
            && i < self.swatches.len()
        {
            self.swatches[i] = self.new_swatch();
            self.save_swatches();
        }
        if let Some(i) = rename
            && i < self.swatches.len()
        {
            self.swatch_name = self.swatches[i].name.clone();
            self.swatch_edit = Some(i);
        }
        if let Some(i) = replace
            && i < self.swatches.len()
        {
            self.swatches[i].color = self.color;
            self.save_swatches();
        }
        if let Some(i) = remove
            && i < self.swatches.len()
        {
            self.swatches[i] = Swatch::empty();
            self.swatch_edit = None;
            self.swatch_hold = None;
            self.swatch_drag = None;
            self.save_swatches();
        }
    }

    fn new_swatch(&self) -> Swatch {
        let count = self.swatches.iter().filter(|s| !s.is_empty()).count();
        Swatch {
            name: format!("Colour {}", count + 1),
            color: self.color,
        }
    }
    fn add_swatch(&mut self) {
        let swatch = self.new_swatch();
        if let Some(i) = self.swatches.iter().position(Swatch::is_empty) {
            self.swatches[i] = swatch;
        } else {
            self.swatches.push(swatch);
            self.swatches
                .resize_with(self.swatches.len().div_ceil(12) * 12, Swatch::empty);
        }
        self.save_swatches();
    }

    pub fn swatch_dialog(&mut self, ctx: &egui::Context) {
        let Some(i) = self.swatch_edit else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new("Name swatch")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let r = ui.text_edit_singleline(&mut self.swatch_name);
                if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    apply = true;
                }
                ui.horizontal(|ui| {
                    apply |= ui.button("Save").clicked();
                    cancel |= ui.button("Cancel").clicked();
                });
            });
        cancel |= ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if apply {
            if let Some(s) = self.swatches.get_mut(i) {
                s.name = self.swatch_name.clone();
                self.save_swatches();
            }
            self.swatch_edit = None;
        } else if cancel {
            self.swatch_edit = None;
        }
    }

    fn save_swatches(&mut self) {
        if let Ok(bytes) = bincode::serialize(&self.swatches)
            && let Err(e) = std::fs::write("jdi-swatches.bin", bytes)
        {
            self.message = Some(e.to_string());
        }
    }
}

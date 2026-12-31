use crate::{app::Jdi, render};
use eframe::egui::{self, Color32, Sense, vec2};

impl Jdi {
    fn layer_thumbnail(
        &mut self,
        ctx: &egui::Context,
        id: u64,
    ) -> Option<(egui::TextureHandle, f32)> {
        if let Some(t) = self.thumbnails.get(&id) {
            return Some(t.clone());
        }
        let node = self.doc.find(id)?;
        let image = render::content_image(node, self.doc.width, self.doc.height);
        let (w, h) = (image.width as usize, image.height as usize);
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        for (i, p) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
            if p[3] != 0 {
                let (x, y) = (i % w, i / w);
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
        let aspect = if left >= right || top >= bottom {
            1.0
        } else {
            (right - left) as f32 / (bottom - top) as f32
        };
        let (tw, th, pixels) = if left >= right || top >= bottom {
            (1, 1, vec![Color32::TRANSPARENT])
        } else {
            let (bw, bh) = (right - left, bottom - top);
            let scale = (40.0 / bw as f32).min(40.0 / bh as f32).min(1.0);
            let (tw, th) = (
                ((bw as f32 * scale).round() as usize).max(1),
                ((bh as f32 * scale).round() as usize).max(1),
            );
            let mut pixels = Vec::with_capacity(tw * th);
            for y in 0..th {
                for x in 0..tw {
                    let x0 = left + x * bw / tw;
                    let x1 = left + (x + 1) * bw / tw;
                    let y0 = top + y * bh / th;
                    let y1 = top + (y + 1) * bh / th;
                    let mut sum = [0u64; 4];
                    let mut count = 0u64;
                    for yy in y0..y1.max(y0 + 1) {
                        for xx in x0..x1.max(x0 + 1) {
                            let p = &image.pixels[(yy * w + xx) * 4..][..4];
                            for c in 0..3 {
                                sum[c] += p[c] as u64 * p[3] as u64;
                            }
                            sum[3] += p[3] as u64;
                            count += 1;
                        }
                    }
                    let a = (sum[3] / count) as u8;
                    let denominator = sum[3].max(1);
                    pixels.push(if sum[3] == 0 {
                        Color32::TRANSPARENT
                    } else {
                        Color32::from_rgba_unmultiplied(
                            (sum[0] / denominator) as u8,
                            (sum[1] / denominator) as u8,
                            (sum[2] / denominator) as u8,
                            a,
                        )
                    });
                }
            }
            (tw, th, pixels)
        };
        let t = ctx.load_texture(
            format!("layer-thumbnail-{id}"),
            egui::ColorImage::new([tw, th], pixels),
            egui::TextureOptions::LINEAR,
        );
        self.thumbnails.insert(id, (t.clone(), aspect));
        Some((t, aspect))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layer_row(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        name: &str,
        depth: usize,
        mut visible: bool,
        clipped: bool,
        group: bool,
    ) {
        use crate::app::DropPosition;
        let texture = self.layer_thumbnail(ui.ctx(), id);
        let selected = self.selected_layers.contains(&id);
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click_and_drag());
        let fill = if selected {
            ui.visuals().selection.bg_fill
        } else if response.hovered() {
            ui.visuals().widgets.hovered.bg_fill
        } else {
            ui.visuals().widgets.inactive.bg_fill
        };
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0, fill);
        let x = rect.left() + 4.0 + depth as f32 * 10.0;
        let check =
            egui::Rect::from_center_size(egui::pos2(x + 9.0, rect.center().y), vec2(18.0, 22.0));
        let preview =
            egui::Rect::from_min_size(egui::pos2(x + 22.0, rect.top() + 3.0), vec2(40.0, 40.0));
        painter.rect_filled(preview, 0, Color32::from_gray(86));
        if let Some((t, aspect)) = &texture {
            let size = if *aspect >= 1.0 {
                vec2(40.0, 40.0 / aspect)
            } else {
                vec2(40.0 * aspect, 40.0)
            };
            painter.image(
                t.id(),
                egui::Rect::from_center_size(preview.center(), size),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let text_rect = egui::Rect::from_min_max(
            egui::pos2(preview.right() + 5.0, rect.top()),
            egui::pos2(rect.right() - 3.0, rect.bottom()),
        );
        let p = painter.with_clip_rect(text_rect.intersect(ui.clip_rect()));
        let text_color = if selected {
            ui.visuals().selection.stroke.color
        } else {
            ui.visuals().text_color()
        };
        p.text(
            egui::pos2(text_rect.left(), rect.top() + 5.0),
            egui::Align2::LEFT_TOP,
            format!(
                "{}{}",
                if group {
                    "□ "
                } else if clipped {
                    "↳ "
                } else {
                    ""
                },
                name
            ),
            egui::FontId::proportional(14.0),
            text_color,
        );
        if let Some(n) = self.doc.find(id) {
            p.text(
                egui::pos2(text_rect.left(), rect.top() + 25.0),
                egui::Align2::LEFT_TOP,
                format!("{}  {:.0}%", n.blend_mode.label(), n.opacity * 100.0),
                egui::FontId::proportional(11.0),
                text_color,
            );
        }
        if ui
            .put(check, egui::Checkbox::new(&mut visible, ""))
            .changed()
        {
            self.snapshot();
            if let Some(n) = self.doc.find_mut(id) {
                n.visible = visible;
            }
            self.invalidate_all();
        } else if response.clicked() {
            let m = ui.input(|i| i.modifiers);
            self.select_layer(id, m.ctrl || m.command, m.shift);
        }
        if response.drag_started() {
            if !selected {
                self.select_only(id);
            }
            self.layer_drag = Some(id);
        }
        if self.layer_drag.is_some()
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
            && rect.contains(pos)
            && ui.clip_rect().contains(pos)
        {
            let fraction = (pos.y - rect.top()) / rect.height();
            let position = if group && (0.25..=0.75).contains(&fraction) {
                DropPosition::Inside
            } else if fraction < 0.5 {
                DropPosition::Above
            } else {
                DropPosition::Below
            };
            self.layer_drop = Some((id, position));
            let stroke = egui::Stroke::new(2.0_f32, Color32::LIGHT_BLUE);
            match position {
                DropPosition::Above => {
                    painter.line_segment([rect.left_top(), rect.right_top()], stroke);
                }
                DropPosition::Below => {
                    painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
                }
                DropPosition::Inside => {
                    painter.rect_stroke(rect, 0, stroke, egui::StrokeKind::Inside);
                }
            }
        }
    }
}

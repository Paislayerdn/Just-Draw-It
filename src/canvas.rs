use crate::{
    app::{Action, Jdi, MouseTrigger, Target, Tool},
    model::{Content, Point, Stroke},
    raster::distance,
    render,
};
use eframe::egui::{self, Pos2, Sense, pos2, vec2};
use std::collections::VecDeque;

struct View {
    center: Pos2,
    scale: f32,
    rotation: f32,
    mirror: bool,
    width: f32,
    height: f32,
}

impl View {
    fn to_screen(&self, p: [f32; 2]) -> Pos2 {
        let x = (p[0] - self.width * 0.5) * self.scale * if self.mirror { -1.0 } else { 1.0 };
        let y = (p[1] - self.height * 0.5) * self.scale;
        let (s, c) = self.rotation.sin_cos();
        self.center + vec2(x * c - y * s, x * s + y * c)
    }

    fn to_doc(&self, p: Pos2) -> [f32; 2] {
        let d = (p - self.center) / self.scale;
        let (s, c) = self.rotation.sin_cos();
        let x = (d.x * c + d.y * s) * if self.mirror { -1.0 } else { 1.0 };
        let y = -d.x * s + d.y * c;
        [x + self.width * 0.5, y + self.height * 0.5]
    }
}

impl Jdi {
    pub fn canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        let rotate = self.navigation_held(&ctx, Action::Rotate)
            || self.mouse_navigation_held(&ctx, Action::Rotate);
        let space = rotate
            || self.navigation_held(&ctx, Action::Pan)
            || self.mouse_navigation_held(&ctx, Action::Pan);
        self.canvas_rect = Some(rect);
        let (down, pointer, delta, scroll, events, time) = ctx.input(|i| {
            (
                i.pointer.button_down(egui::PointerButton::Primary),
                i.pointer.interact_pos(),
                i.pointer.delta(),
                i.raw_scroll_delta.y,
                i.events.clone(),
                i.time,
            )
        });
        let fit = (rect.width() / self.doc.width as f32)
            .min(rect.height() / self.doc.height as f32)
            .max(0.01)
            * 0.94;
        if response.hovered() && scroll != 0.0 {
            let trigger = if scroll > 0.0 {
                MouseTrigger::WheelUp
            } else {
                MouseTrigger::WheelDown
            };
            match self.mouse_action(&ctx, trigger) {
                Some(Action::Zoom) => {
                    if let Some(pointer) = pointer {
                        let old = View {
                            center: rect.center() + self.pan,
                            scale: fit * self.zoom,
                            rotation: self.rotation,
                            mirror: self.mirrored,
                            width: self.doc.width as f32,
                            height: self.doc.height as f32,
                        };
                        self.zoom_anchor = Some((pointer, old.to_doc(pointer)));
                    }
                    self.zoom_target = (self.zoom_target * (scroll * 0.003).exp()).clamp(0.1, 16.0);
                    if !self.smooth_zoom {
                        self.zoom = self.zoom_target;
                        self.keep_zoom_anchor();
                        self.zoom_anchor = None;
                    } else {
                        ctx.request_repaint();
                    }
                }
                Some(action) => self.run_action(action),
                None => {}
            }
        }
        if response.hovered() {
            for (trigger, button) in [
                (MouseTrigger::Middle, egui::PointerButton::Middle),
                (MouseTrigger::Secondary, egui::PointerButton::Secondary),
            ] {
                if ctx.input(|i| i.pointer.button_pressed(button))
                    && let Some(action) = self.mouse_action(&ctx, trigger)
                {
                    self.run_action(action);
                }
            }
        }
        let navigation_down = down
            || self.mouse_navigation_held(&ctx, Action::Pan)
            || self.mouse_navigation_held(&ctx, Action::Rotate);
        if space
            && navigation_down
            && (response.hovered() || self.nav_last.is_some())
            && !self.stroke_active
        {
            if self.nav_last.is_some() {
                self.zoom_anchor = None;
                if rotate {
                    self.rotation += delta.x * 0.01;
                } else {
                    self.pan += delta;
                }
            }
            self.nav_last = pointer;
        } else {
            self.nav_last = None;
        }
        if response.hovered() || self.nav_last.is_some() {
            ctx.set_cursor_icon(if rotate {
                egui::CursorIcon::ResizeNeSw
            } else if space {
                if navigation_down {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                }
            } else if self.tool == Tool::Point {
                egui::CursorIcon::PointingHand
            } else if self.tool == Tool::Pressure {
                egui::CursorIcon::ResizeVertical
            } else {
                egui::CursorIcon::Crosshair
            });
        }
        let view = View {
            center: rect.center() + self.pan,
            scale: fit * self.zoom,
            rotation: self.rotation,
            mirror: self.mirrored,
            width: self.doc.width as f32,
            height: self.doc.height as f32,
        };
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0, egui::Color32::from_gray(112));
        let corners = [
            view.to_screen([0.0, 0.0]),
            view.to_screen([view.width, 0.0]),
            view.to_screen([view.width, view.height]),
            view.to_screen([0.0, view.height]),
        ];
        let texture = self.texture.as_ref().map(|t| t.id());
        if let Some(texture) = texture {
            let mut mesh = egui::Mesh::with_texture(texture);
            for (pos, uv) in corners.into_iter().zip([
                pos2(0.0, 0.0),
                pos2(1.0, 0.0),
                pos2(1.0, 1.0),
                pos2(0.0, 1.0),
            ]) {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv,
                    color: egui::Color32::WHITE,
                });
            }
            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
            // The white paper is a display background and is not part of the document.
            painter.add(egui::Shape::convex_polygon(
                corners.to_vec(),
                egui::Color32::WHITE,
                egui::Stroke::NONE,
            ));
            painter.add(egui::Shape::mesh(mesh));
        }
        let on_scrollbar = self.show_scrollbars && self.canvas_scrollbars(ui, rect, fit);
        for event in events {
            match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } if response.hovered() && !space && !on_scrollbar && rect.contains(pos) => {
                    let p = view.to_doc(pos);
                    if p[0] >= 0.0 && p[1] >= 0.0 && p[0] < view.width && p[1] < view.height {
                        self.begin_stroke(p, view.scale);
                        if self.stroke_active {
                            self.sample_raw = Some(p);
                            self.sample_time = time;
                        }
                    }
                }
                egui::Event::PointerMoved(pos) if self.stroke_active && !space => {
                    self.sample_stroke(view.to_doc(pos), time, false);
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } if self.stroke_active => {
                    self.sample_stroke(view.to_doc(pos), time, true);
                    self.end_stroke();
                    self.sample_raw = None;
                }
                _ => {}
            }
        }
        if response.hovered()
            && !space
            && !on_scrollbar
            && let Some(p) = pointer
        {
            painter.circle_stroke(
                p,
                (self.size * view.scale * 0.5).max(2.0),
                egui::Stroke::new(1.0_f32, egui::Color32::BLACK),
            );
        }
        if self.tool == Tool::Gradient
            && let (Some(start), Some(end)) = (self.gradient_start, self.last)
        {
            painter.line_segment(
                [view.to_screen(start), view.to_screen(end)],
                egui::Stroke::new(1.5_f32, egui::Color32::YELLOW),
            );
        }
        if (self.tool == Tool::Point || self.tool == Tool::Pressure)
            && let Some(crate::model::Node {
                content: Content::Hybrid(h),
                ..
            }) = self.doc.find(self.selected)
        {
            for stroke in &h.strokes {
                for point in &stroke.points {
                    painter.circle_filled(
                        view.to_screen(point.position),
                        2.5,
                        egui::Color32::YELLOW,
                    );
                }
            }
        }
        // Texture updates made here are visible in this frame's canvas mesh.
        self.rebuild(&ctx);
    }

    fn canvas_scrollbars(&mut self, ui: &mut egui::Ui, rect: egui::Rect, fit: f32) -> bool {
        let mut over_bar = false;
        let (sin, cos) = self.rotation.sin_cos();
        let scale = fit * self.zoom;
        let extent = vec2(
            (cos.abs() * self.doc.width as f32 + sin.abs() * self.doc.height as f32) * scale,
            (sin.abs() * self.doc.width as f32 + cos.abs() * self.doc.height as f32) * scale,
        );
        for horizontal in [true, false] {
            let (visible, total) = if horizontal {
                (rect.width(), extent.x)
            } else {
                (rect.height(), extent.y)
            };
            if visible <= 20.0 {
                continue;
            }
            let track = if horizontal {
                egui::Rect::from_min_max(
                    pos2(rect.left(), rect.bottom() - 11.0),
                    pos2(rect.right() - 11.0, rect.bottom()),
                )
            } else {
                egui::Rect::from_min_max(
                    pos2(rect.right() - 11.0, rect.top()),
                    pos2(rect.right(), rect.bottom() - 11.0),
                )
            };
            let length = if horizontal {
                track.width()
            } else {
                track.height()
            };
            let thumb_len = (length * visible / total.max(visible)).clamp(12.0, length);
            let pan = if horizontal { self.pan.x } else { self.pan.y };
            let range = ((total - visible) * 0.5).max(0.0);
            let t = if range > 0.0 {
                ((range - pan) / (2.0 * range)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let offset = t * (length - thumb_len);
            let thumb = if horizontal {
                egui::Rect::from_min_size(
                    track.min + vec2(offset, 0.0),
                    vec2(thumb_len, track.height()),
                )
            } else {
                egui::Rect::from_min_size(
                    track.min + vec2(0.0, offset),
                    vec2(track.width(), thumb_len),
                )
            };
            let response = ui.interact(
                track,
                ui.id().with(("canvas-scroll", horizontal)),
                Sense::click_and_drag(),
            );
            over_bar |= response.hovered()
                || response.dragged()
                || ui.input(|i| i.pointer.hover_pos().is_some_and(|p| track.contains(p)));
            if range > 0.0
                && (response.dragged() || response.clicked())
                && let Some(p) = response.interact_pointer_pos()
            {
                let coord = if horizontal {
                    p.x - track.left()
                } else {
                    p.y - track.top()
                };
                let t = ((coord - thumb_len * 0.5) / (length - thumb_len).max(1.0)).clamp(0.0, 1.0);
                let value = range * (1.0 - 2.0 * t);
                if horizontal {
                    self.pan.x = value;
                } else {
                    self.pan.y = value;
                }
                self.zoom_anchor = None;
            }
            let painter = ui.painter().with_clip_rect(rect);
            painter.rect_filled(track, 0, egui::Color32::from_gray(76));
            painter.rect_filled(
                thumb,
                0,
                egui::Color32::from_gray(if response.hovered() { 160 } else { 120 }),
            );
        }
        over_bar
    }

    pub fn navigator_corners(&self) -> Option<[[f32; 2]; 4]> {
        let rect = self.canvas_rect?;
        let fit = (rect.width() / self.doc.width as f32)
            .min(rect.height() / self.doc.height as f32)
            .max(0.01)
            * 0.94;
        let view = View {
            center: rect.center() + self.pan,
            scale: fit * self.zoom,
            rotation: self.rotation,
            mirror: self.mirrored,
            width: self.doc.width as f32,
            height: self.doc.height as f32,
        };
        Some(
            [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ]
            .map(|p| view.to_doc(p)),
        )
    }

    pub fn navigator_center(&mut self, p: [f32; 2]) {
        let Some(rect) = self.canvas_rect else {
            return;
        };
        let fit = (rect.width() / self.doc.width as f32)
            .min(rect.height() / self.doc.height as f32)
            .max(0.01)
            * 0.94
            * self.zoom;
        let x = (p[0] - self.doc.width as f32 * 0.5) * fit * if self.mirrored { -1.0 } else { 1.0 };
        let y = (p[1] - self.doc.height as f32 * 0.5) * fit;
        let (sin, cos) = self.rotation.sin_cos();
        self.zoom_anchor = None;
        self.pan = -vec2(x * cos - y * sin, x * sin + y * cos);
    }

    fn nearest_point(&self, p: [f32; 2], scale: f32) -> Option<(usize, usize)> {
        let crate::model::Node {
            content: Content::Hybrid(h),
            ..
        } = self.doc.find(self.selected)?
        else {
            return None;
        };
        h.strokes
            .iter()
            .enumerate()
            .flat_map(|(si, s)| {
                s.points
                    .iter()
                    .enumerate()
                    .map(move |(pi, q)| ((si, pi), distance(p, q.position)))
            })
            .filter(|(_, d)| *d < 12.0 / scale)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(indices, _)| indices)
    }

    fn begin_stroke(&mut self, p: [f32; 2], scale: f32) {
        if matches!(self.tool, Tool::Wand | Tool::ColorRange) {
            self.select_at(p);
            return;
        }
        if self.tool == Tool::Linework
            && !matches!(
                self.doc.find(self.selected).map(|n| &n.content),
                Some(Content::Hybrid(_))
            )
        {
            self.message = Some("Select a hybrid layer to draw linework.".into());
            return;
        }
        if matches!(self.tool, Tool::Point | Tool::Pressure) {
            let Some(indices) = self.nearest_point(p, scale) else {
                return;
            };
            self.snapshot();
            self.point_drag = Some(indices);
            if let Some(crate::model::Node {
                content: Content::Hybrid(h),
                ..
            }) = self.doc.find(self.selected)
            {
                self.pressure_start = Some((p[1], h.strokes[indices.0].points[indices.1].width));
            }
            self.stroke_active = true;
            self.last = Some(p);
            return;
        }
        if self.doc.find(self.selected).is_none() {
            return;
        }
        self.snapshot();
        self.stroke_active = true;
        self.last = Some(p);
        if self.tool == Tool::Gradient {
            self.gradient_start = Some(p);
        } else if self.tool == Tool::Linework {
            let color = self.color;
            let size = self.size;
            if let Some(crate::model::Node {
                content: Content::Hybrid(h),
                ..
            }) = self.doc.find_mut(self.selected)
            {
                h.strokes.push(Stroke {
                    color,
                    points: vec![Point {
                        position: p,
                        width: size,
                    }],
                });
            }
        } else {
            self.paint_at(p, p);
        }
        self.invalidate_stroke(p, p, self.size * 0.5);
    }

    fn sample_stroke(&mut self, p: [f32; 2], time: f64, force: bool) {
        let Some(previous) = self.sample_raw else {
            return;
        };
        let travel = distance(previous, p);
        if travel < 0.01 {
            return;
        }
        let elapsed_ms = (time - self.sample_time) * 1000.0;
        if force || travel >= self.sample_distance || elapsed_ms >= self.sample_interval_ms as f64 {
            self.continue_stroke(p);
            self.sample_raw = Some(p);
            self.sample_time = time;
        }
    }

    fn continue_stroke(&mut self, p: [f32; 2]) {
        let Some(last) = self.last else {
            return;
        };
        if distance(last, p) < 0.25 {
            return;
        }
        let strength = self.stabilization.clamp(0.0, 0.9);
        let next = [
            last[0] * strength + p[0] * (1.0 - strength),
            last[1] * strength + p[1] * (1.0 - strength),
        ];
        if self.tool == Tool::Gradient {
            self.last = Some(p);
            return;
        }
        if let Some((si, pi)) = self.point_drag {
            if let Some(crate::model::Node {
                content: Content::Hybrid(h),
                ..
            }) = self.doc.find_mut(self.selected)
            {
                let point = &mut h.strokes[si].points[pi];
                if self.tool == Tool::Pressure {
                    if let Some((start, width)) = self.pressure_start {
                        point.width = (width + (start - p[1]) * 0.5).clamp(0.5, 256.0);
                    }
                } else {
                    point.position = next;
                }
            }
        } else if self.tool == Tool::Linework {
            let size = self.size;
            if let Some(crate::model::Node {
                content: Content::Hybrid(h),
                ..
            }) = self.doc.find_mut(self.selected)
                && let Some(stroke) = h.strokes.last_mut()
                && distance(last, next) >= 1.0
            {
                stroke.points.push(Point {
                    position: next,
                    width: size,
                });
            }
        } else {
            self.paint_at(last, next);
        }
        self.last = Some(next);
        if self.point_drag.is_some() {
            self.invalidate_all();
        } else {
            self.invalidate_stroke(last, next, self.size * 0.5);
        }
    }

    fn paint_at(&mut self, a: [f32; 2], b: [f32; 2]) {
        let size = self.size;
        let tool = self.tool;
        let target = self.target;
        let color = self.color;
        let (w, h) = (self.doc.width, self.doc.height);
        if matches!(tool, Tool::SelectPen | Tool::SelectEraser) {
            let mask = self
                .selection
                .get_or_insert_with(|| vec![0; w as usize * h as usize]);
            crate::raster::visit_capsule(a, b, size, size, w, h, |x, y, coverage| {
                let value = &mut mask[y as usize * w as usize + x as usize];
                if tool == Tool::SelectPen {
                    *value = (*value as f32).max(coverage * 255.0) as u8;
                } else {
                    *value = (*value as f32 * (1.0 - coverage)) as u8;
                }
            });
            return;
        }
        let selection = self.selection.as_deref();
        let Some(node) = self.doc.find_mut(self.selected) else {
            return;
        };
        let image = match target {
            Target::Mask => node.mask.as_mut(),
            Target::EffectMask(i) => node.effects.get_mut(i).and_then(|e| e.mask.as_mut()),
            Target::Base => match &mut node.content {
                Content::Hybrid(h) => Some(&mut h.base),
                _ => None,
            },
            Target::Paint => match &mut node.content {
                Content::Hybrid(h) => Some(&mut h.paint),
                _ => None,
            },
            Target::Content => match &mut node.content {
                Content::Raster(i) => Some(i),
                Content::Hybrid(h) => Some(&mut h.paint),
                _ => None,
            },
        };
        if let Some(image) = image {
            let mask = matches!(target, Target::Mask | Target::EffectMask(_));
            let erase = tool == Tool::Eraser && !mask;
            let color = if mask {
                if tool == Tool::Eraser {
                    [0, 0, 0, 255]
                } else {
                    [255; 4]
                }
            } else {
                color
            };
            crate::raster::visit_capsule(a, b, size, size, w, h, |x, y, coverage| {
                let i = y as usize * w as usize + x as usize;
                let coverage = coverage * selection.map_or(1.0, |m| m[i] as f32 / 255.0);
                if erase {
                    image.pixels[i * 4 + 3] =
                        (image.pixels[i * 4 + 3] as f32 * (1.0 - coverage)).round() as u8;
                } else {
                    image.blend_pixel(x as i32, y as i32, color, coverage);
                }
            });
        }
    }

    fn end_stroke(&mut self) {
        self.thumbnails.clear();
        if self.tool == Tool::Gradient
            && let (Some(start), Some(end)) = (self.gradient_start.take(), self.last)
        {
            let target = self.target;
            if let Some(node) = self.doc.find_mut(self.selected) {
                let image = match target {
                    Target::Mask => node.mask.as_mut(),
                    Target::EffectMask(i) => node.effects.get_mut(i).and_then(|e| e.mask.as_mut()),
                    Target::Base => match &mut node.content {
                        Content::Hybrid(h) => Some(&mut h.base),
                        _ => None,
                    },
                    Target::Paint => match &mut node.content {
                        Content::Hybrid(h) => Some(&mut h.paint),
                        _ => None,
                    },
                    Target::Content => match &mut node.content {
                        Content::Raster(i) => Some(i),
                        Content::Hybrid(h) => Some(&mut h.paint),
                        _ => None,
                    },
                };
                if let Some(image) = image {
                    crate::gradient::apply(
                        image,
                        start,
                        end,
                        self.gradient_radial,
                        &self.gradient_stops,
                        self.selection.as_deref(),
                        matches!(target, Target::Mask | Target::EffectMask(_)),
                    );
                }
            }
        }
        if (self.tool == Tool::Linework || self.point_drag.is_some())
            && let Some(crate::model::Node {
                content: Content::Hybrid(h),
                ..
            }) = self.doc.find_mut(self.selected)
        {
            h.regenerate();
        }
        self.stroke_active = false;
        self.last = None;
        self.point_drag = None;
        self.pressure_start = None;
        if self.tool == Tool::Linework
            || self.tool == Tool::Gradient
            || matches!(self.tool, Tool::Point | Tool::Pressure)
        {
            self.invalidate_all();
        }
    }

    fn select_at(&mut self, p: [f32; 2]) {
        let w = self.doc.width as usize;
        let h = self.doc.height as usize;
        let x = p[0] as usize;
        let y = p[1] as usize;
        if x >= w || y >= h {
            return;
        }
        let image = if self.sample_merged {
            render::composite(&self.doc.nodes, self.doc.width, self.doc.height)
        } else if let Some(node) = self.doc.find(self.selected) {
            render::composite(std::slice::from_ref(node), self.doc.width, self.doc.height)
        } else {
            return;
        };
        let start = y * w + x;
        let target = &image.pixels[start * 4..start * 4 + 4];
        let matches = |i: usize| {
            image.pixels[i * 4..i * 4 + 4]
                .iter()
                .zip(target)
                .all(|(a, b)| a.abs_diff(*b) <= self.tolerance)
        };
        let mut mask = vec![0; w * h];
        if self.tool == Tool::ColorRange {
            for (i, v) in mask.iter_mut().enumerate() {
                if matches(i) {
                    *v = 255;
                }
            }
        } else {
            let mut queue = VecDeque::from([start]);
            mask[start] = 255;
            while let Some(i) = queue.pop_front() {
                let mut visit = |j: usize| {
                    if mask[j] == 0 && matches(j) {
                        mask[j] = 255;
                        queue.push_back(j);
                    }
                };
                if i % w > 0 {
                    visit(i - 1);
                }
                if i % w + 1 < w {
                    visit(i + 1);
                }
                if i >= w {
                    visit(i - w);
                }
                if i + w < w * h {
                    visit(i + w);
                }
            }
        }
        self.selection = Some(mask);
        self.invalidate_all();
    }
}

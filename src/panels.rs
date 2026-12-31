use crate::{
    app::{Jdi, Target, Tool},
    model::*,
    raster::Image,
    render,
};
use eframe::egui::{self, Color32};

fn rows(nodes: &[Node], depth: usize, out: &mut Vec<(u64, String, usize, bool, bool, bool)>) {
    for node in nodes.iter().rev() {
        out.push((
            node.id,
            node.name.clone(),
            depth,
            node.visible,
            node.clipped,
            matches!(node.content, Content::Group(_)),
        ));
        if let Content::Group(children) = &node.content {
            rows(children, depth + 1, out);
        }
    }
}

fn navigator_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    log: bool,
) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([42.0, 20.0], egui::Label::new(label));
        let width = (ui.available_width() - 58.0 - ui.spacing().item_spacing.x * 2.0).max(20.0);
        ui.spacing_mut().slider_width = width;
        let changed = ui
            .add(
                egui::Slider::new(value, range.clone())
                    .show_value(false)
                    .logarithmic(log),
            )
            .changed();
        changed
            | ui.add_sized(
                [54.0, 20.0],
                egui::DragValue::new(value)
                    .range(range)
                    .suffix(suffix)
                    .speed(1.0),
            )
            .changed()
    })
    .inner
}

impl Jdi {
    pub fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                let button = |label: &str| {
                    egui::Button::new(label.to_owned()).min_size(egui::vec2(76.0, 22.0))
                };
                egui::containers::menu::MenuButton::from_button(button("File")).ui(ui, |ui| {
                    if ui.button("New…").clicked() {
                        self.new_open = true;
                        ui.close();
                    }
                    if ui.button("Open…").clicked() {
                        self.open();
                        ui.close();
                    }
                    if ui.button("Save").clicked() {
                        self.save(false);
                        ui.close();
                    }
                    if ui.button("Save as…").clicked() {
                        self.save(true);
                        ui.close();
                    }
                });
                egui::containers::menu::MenuButton::from_button(button("Edit")).ui(ui, |ui| {
                    if ui
                        .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                        .clicked()
                    {
                        self.undo();
                        ui.close();
                    }
                    if ui
                        .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                        .clicked()
                    {
                        self.redo();
                        ui.close();
                    }
                });
                egui::containers::menu::MenuButton::from_button(button("View")).ui(ui, |ui| {
                    let mut changed = ui
                        .checkbox(&mut self.navigator_controls, "Navigator controls")
                        .changed();
                    changed |= ui
                        .checkbox(&mut self.show_scrollbars, "Canvas scrollbars")
                        .changed();
                    changed |= ui.checkbox(&mut self.locked, "Lock panels").changed();
                    if changed {
                        self.save_view_preferences();
                    }
                    if ui
                        .add_enabled(!self.locked, egui::Button::new("Swap panel sides"))
                        .clicked()
                    {
                        self.layers_left = !self.layers_left;
                        self.save_view_preferences();
                        ui.close();
                    }
                    if ui
                        .checkbox(&mut self.smooth_zoom, "Interpolated zoom")
                        .changed()
                    {
                        if !self.smooth_zoom {
                            self.zoom = self.zoom_target;
                        }
                        self.save_input_preferences();
                    }
                    if ui
                        .button(if self.fullscreen {
                            "Exit fullscreen · F11"
                        } else {
                            "Fullscreen · F11"
                        })
                        .clicked()
                    {
                        self.toggle_fullscreen(ctx);
                        ui.close();
                    }
                    if ui.button("Reset view").clicked() {
                        self.reset_view();
                        ui.close();
                    }
                    if ui.button("Mirror").clicked() {
                        self.mirrored = !self.mirrored;
                        ui.close();
                    }
                });
                if ui.add(button("Effects…")).clicked() {
                    self.effects_open = true;
                }
                if ui.add(button("Settings")).clicked() {
                    self.settings_open = true;
                }
                ui.separator();
                ui.label("Stabilizer");
                if ui
                    .add(egui::Slider::new(&mut self.stabilization, 0.0..=0.9).show_value(false))
                    .changed()
                {
                    self.save_input_preferences();
                }
            });
        });
    }

    fn settings_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new("Settings")
            .open(&mut open)
            .default_width(350.0)
            .show(ctx, |ui| {
                ui.heading("Application");
                if ui.button("Keyboard and mouse shortcuts…").clicked() {
                    self.shortcuts_open = true;
                }
                if ui
                    .add(egui::Slider::new(&mut self.history_limit, 0..=32).text("Undo steps"))
                    .changed()
                {
                    self.save_app_settings();
                }
                ui.separator();
                ui.heading("Input");
                let mut changed = ui
                    .add(
                        egui::Slider::new(&mut self.sample_distance, 0.5..=20.0)
                            .text("Point distance (px)"),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut self.sample_interval_ms, 1.0..=50.0)
                            .text("Max interval (ms)"),
                    )
                    .changed();
                ui.small("A point is sampled when either limit is reached.");
                if changed {
                    self.save_input_preferences();
                }
            });
        self.settings_open = open;
    }

    pub fn side_panels(&mut self, ctx: &egui::Context) {
        let layer_panel = if self.layers_left {
            egui::SidePanel::left("layers")
        } else {
            egui::SidePanel::right("layers")
        };
        layer_panel
            .default_width(235.0)
            .min_width(170.0)
            .resizable(!self.locked)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("layers-scroll")
                    .show(ui, |ui| self.layers_panel(ui));
            });
        let tools_panel = if self.layers_left {
            egui::SidePanel::right("tools")
        } else {
            egui::SidePanel::left("tools")
        };
        tools_panel
            .default_width(210.0)
            .min_width(160.0)
            .resizable(!self.locked)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("tools-scroll")
                    .show(ui, |ui| self.tools_panel(ui));
            });
    }

    fn layers_panel(&mut self, ui: &mut egui::Ui) {
        let header = ui.add(
            egui::Label::new(egui::RichText::new("Navigator").heading()).sense(egui::Sense::drag()),
        );
        if !self.locked && header.drag_started() {
            self.dock_drag = Some(true);
        }
        if let Some(texture) = &self.texture {
            let (area, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 110.0),
                egui::Sense::click_and_drag(),
            );
            let painter = ui.painter().with_clip_rect(area);
            painter.rect_filled(area, 0, Color32::from_gray(112));
            let aspect = self.doc.width as f32 / self.doc.height as f32;
            let width = area.width().min(area.height() * aspect);
            let size = egui::vec2(width, width / aspect);
            let image_rect = egui::Rect::from_center_size(area.center(), size);
            painter.rect_filled(image_rect, 0, Color32::WHITE);
            painter.image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            if let Some(corners) = self.navigator_corners() {
                let points: Vec<_> = corners
                    .into_iter()
                    .map(|p| {
                        egui::pos2(
                            image_rect.left() + p[0] / self.doc.width as f32 * image_rect.width(),
                            image_rect.top() + p[1] / self.doc.height as f32 * image_rect.height(),
                        )
                    })
                    .collect();
                painter
                    .with_clip_rect(image_rect)
                    .add(egui::Shape::closed_line(
                        points,
                        egui::Stroke::new(1.0_f32, Color32::YELLOW),
                    ));
            }
            if response.double_clicked() {
                self.reset_view();
            } else if (response.clicked() || response.dragged())
                && let Some(p) = response.interact_pointer_pos()
            {
                let x = ((p.x - image_rect.left()) / image_rect.width()).clamp(0.0, 1.0)
                    * self.doc.width as f32;
                let y = ((p.y - image_rect.top()) / image_rect.height()).clamp(0.0, 1.0)
                    * self.doc.height as f32;
                self.navigator_center([x, y]);
            }
        }
        if self.navigator_controls {
            let mut percent = self.zoom_target * 100.0;
            if navigator_slider(ui, "Zoom", &mut percent, 10.0..=1600.0, "%", true) {
                self.zoom_target = percent / 100.0;
                self.zoom = self.zoom_target;
                self.zoom_anchor = None;
            }
            let mut degrees = self.rotation.to_degrees();
            if navigator_slider(ui, "Rotate", &mut degrees, -180.0..=180.0, "°", false) {
                self.rotation = degrees.to_radians();
                self.zoom_anchor = None;
            }
        }
        ui.separator();
        ui.heading("Layers");
        if let Some(node) = self.doc.find(self.selected) {
            let mut name = node.name.clone();
            let mut opacity = node.opacity;
            let mut mode = node.blend_mode;
            let group = matches!(node.content, Content::Group(_));
            let mut clipped = node.clipped;
            if ui.checkbox(&mut clipped, "Clipping").changed() {
                self.snapshot();
                for id in self.selected_layers.clone() {
                    if let Some(n) = self.doc.find_mut(id) {
                        n.clipped = clipped;
                    }
                }
                self.invalidate_all();
            }
            ui.label("Layer name");
            if ui.text_edit_singleline(&mut name).changed()
                && self.doc.find(self.selected).is_some_and(|n| n.name != name)
            {
                self.snapshot();
                if let Some(n) = self.doc.find_mut(self.selected) {
                    n.name = name;
                }
            }
            ui.horizontal(|ui| {
                ui.label("Mode");
                egui::ComboBox::from_id_salt("layer-blend-mode")
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for m in crate::blend::BlendMode::ALL {
                            if m != crate::blend::BlendMode::PassThrough || group {
                                ui.selectable_value(&mut mode, m, m.label());
                            }
                        }
                    });
            });
            if self
                .doc
                .find(self.selected)
                .is_some_and(|n| n.blend_mode != mode)
            {
                self.snapshot();
                for id in self.selected_layers.clone() {
                    if let Some(n) = self.doc.find_mut(id)
                        && (mode != crate::blend::BlendMode::PassThrough
                            || matches!(n.content, Content::Group(_)))
                    {
                        n.blend_mode = mode;
                    }
                }
                self.invalidate_all();
            }
            if ui
                .add(egui::Slider::new(&mut opacity, 0.0..=1.0).text("Opacity"))
                .changed()
            {
                self.snapshot();
                for id in self.selected_layers.clone() {
                    if let Some(n) = self.doc.find_mut(id) {
                        n.opacity = opacity;
                    }
                }
                self.invalidate_all();
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("↑").on_hover_text("Move up").clicked() {
                self.move_layer(true);
            }
            if ui.button("↓").on_hover_text("Move down").clicked() {
                self.move_layer(false);
            }
            if ui.button("+ Layer").clicked() {
                self.add("Layer");
            }
            if ui.button("+ Hybrid").clicked() {
                self.add("Hybrid");
            }
            if ui.button("+ Group").clicked() {
                self.add("Group");
            }
            if ui.button("Delete").clicked() {
                self.delete();
            }
            if ui.button("Mask").clicked() {
                let (w, h) = (self.doc.width, self.doc.height);
                if self.doc.find(self.selected).is_some() {
                    self.snapshot();
                    if let Some(node) = self.doc.find_mut(self.selected)
                        && node.mask.is_none()
                    {
                        node.mask = Some(Image::new(w, h, [255; 4]));
                    }
                    self.target = Target::Mask;
                    self.tool = Tool::Brush;
                    self.invalidate_all();
                }
            }
        });
        ui.separator();
        self.layer_drop = None;
        let mut list = vec![];
        rows(&self.doc.nodes, 0, &mut list);
        egui::ScrollArea::vertical()
            .id_salt("layer-list")
            .max_height(300.0)
            .show(ui, |ui| {
                for (id, name, depth, visible, clipped, group) in list {
                    self.layer_row(ui, id, &name, depth, visible, clipped, group);
                }
            });
        if ui.input(|i| i.pointer.any_released())
            && self.layer_drag.take().is_some()
            && let Some((target, position)) = self.layer_drop.take()
        {
            self.drop_layers(target, position);
        }
        ui.separator();
        if self.doc.find(self.selected).is_none() {
            return;
        }
        if let Some(n) = self.doc.find(self.selected) {
            let has_mask = n.mask.is_some();
            if has_mask {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.target == Target::Content, "Content")
                        .clicked()
                    {
                        self.target = Target::Content;
                    }
                    if ui
                        .selectable_label(self.target == Target::Mask, "Mask")
                        .clicked()
                    {
                        self.target = Target::Mask;
                        self.tool = Tool::Brush;
                    }
                    if ui.button("Remove mask").clicked() {
                        self.snapshot();
                        if let Some(n) = self.doc.find_mut(self.selected) {
                            n.mask = None;
                        }
                        self.target = Target::Content;
                        self.invalidate_all();
                    }
                });
            }
        }
        if !matches!(
            self.doc.find(self.selected).map(|n| &n.content),
            Some(Content::Group(_))
        ) && ui
            .selectable_label(
                self.target == Target::Content || self.target == Target::Paint,
                "Edit paint",
            )
            .clicked()
        {
            self.target = Target::Content;
            self.tool = Tool::Brush;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Move out").clicked() {
                self.move_out();
            }
            ui.menu_button("Move into…", |ui| {
                let mut groups = vec![];
                fn collect(nodes: &[Node], groups: &mut Vec<(u64, String)>) {
                    for n in nodes {
                        if let Content::Group(children) = &n.content {
                            groups.push((n.id, n.name.clone()));
                            collect(children, groups);
                        }
                    }
                }
                collect(&self.doc.nodes, &mut groups);
                for (id, name) in groups {
                    if ui.button(name).clicked() {
                        self.move_into(id);
                        ui.close();
                    }
                }
            });
        });
        self.hybrid_controls(ui);
    }

    fn hybrid_controls(&mut self, ui: &mut egui::Ui) {
        let Some(Node {
            content: Content::Hybrid(h),
            ..
        }) = self.doc.find(self.selected)
        else {
            return;
        };
        let (mut automatic, mut gap, mut mode, mut base_color) =
            (h.automatic, h.gap, h.clip_mode, h.base_color);
        ui.separator();
        ui.label("Hybrid");
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(
                    self.tool == Tool::Linework && self.target == Target::Content,
                    "Outline",
                )
                .clicked()
            {
                self.target = Target::Content;
                self.tool = Tool::Linework;
            }
            if ui
                .selectable_label(self.target == Target::Paint, "Paint")
                .clicked()
            {
                self.target = Target::Paint;
                self.tool = Tool::Brush;
            }
            if ui
                .selectable_label(self.target == Target::Base, "Base")
                .clicked()
            {
                if automatic {
                    self.pending_base = Some(self.selected);
                } else {
                    self.target = Target::Base;
                    self.tool = Tool::Brush;
                }
            }
        });
        let was_automatic = automatic;
        let mut changed = ui.checkbox(&mut automatic, "Automatic base").changed();
        changed |= ui
            .add(egui::Slider::new(&mut gap, 0.0..=30.0).text("Gap close"))
            .changed();
        ui.horizontal(|ui| {
            ui.label("Base colour");
            let mut c = Color32::from_rgba_unmultiplied(
                base_color[0],
                base_color[1],
                base_color[2],
                base_color[3],
            );
            if egui::color_picker::color_edit_button_srgba(
                ui,
                &mut c,
                egui::color_picker::Alpha::Opaque,
            )
            .changed()
            {
                base_color = c.to_array();
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Clip");
            egui::ComboBox::from_id_salt("clip-mode")
                .selected_text(format!("{mode:?}"))
                .show_ui(ui, |ui| {
                    for m in [ClipMode::Base, ClipMode::Outline, ClipMode::Both] {
                        changed |= ui
                            .selectable_value(&mut mode, m, format!("{m:?}"))
                            .changed();
                    }
                });
        });
        if changed {
            if !was_automatic && automatic {
                self.pending_auto = Some(self.selected);
                automatic = false;
            }
            self.snapshot();
            if let Some(Node {
                content: Content::Hybrid(h),
                ..
            }) = self.doc.find_mut(self.selected)
            {
                h.automatic = automatic;
                h.gap = gap;
                h.clip_mode = mode;
                h.base_color = base_color;
                h.regenerate();
            }
            self.invalidate_all();
        }
    }

    fn tools_panel(&mut self, ui: &mut egui::Ui) {
        let header = ui.add(
            egui::Label::new(egui::RichText::new("Colour").heading()).sense(egui::Sense::drag()),
        );
        if !self.locked && header.drag_started() {
            self.dock_drag = Some(false);
        }
        self.colour_panel(ui);
        ui.separator();
        ui.heading("Tools");
        egui::Grid::new("tools-grid")
            .num_columns(2)
            .spacing([4.0, 4.0])
            .show(ui, |ui| {
                for (i, tool) in Tool::ALL.into_iter().enumerate() {
                    if ui
                        .selectable_label(self.tool == tool, tool.label())
                        .clicked()
                    {
                        self.tool = tool;
                        if matches!(tool, Tool::Linework | Tool::Point | Tool::Pressure) {
                            self.target = Target::Content;
                        }
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        ui.separator();
        ui.add(
            egui::Slider::new(&mut self.size, 0.5..=128.0)
                .text("Size")
                .logarithmic(true),
        );
        if self.tool == Tool::Gradient {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.gradient_radial, false, "Linear");
                ui.selectable_value(&mut self.gradient_radial, true, "Radial");
            });
            if ui.button("Use current colour → transparent").clicked() {
                self.gradient_stops = vec![
                    crate::gradient::Stop {
                        offset: 0.0,
                        color: self.color,
                    },
                    crate::gradient::Stop {
                        offset: 1.0,
                        color: [self.color[0], self.color[1], self.color[2], 0],
                    },
                ];
            }
            let mut remove = None;
            let can_remove = self.gradient_stops.len() > 2;
            for (i, stop) in self.gradient_stops.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let mut c = Color32::from_rgba_unmultiplied(
                        stop.color[0],
                        stop.color[1],
                        stop.color[2],
                        stop.color[3],
                    );
                    if egui::color_picker::color_edit_button_srgba(
                        ui,
                        &mut c,
                        egui::color_picker::Alpha::OnlyBlend,
                    )
                    .changed()
                    {
                        stop.color = c.to_srgba_unmultiplied();
                    }
                    ui.add(
                        egui::DragValue::new(&mut stop.offset)
                            .range(0.0..=1.0)
                            .speed(0.01),
                    );
                    if ui.add_enabled(can_remove, egui::Button::new("−")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.gradient_stops.remove(i);
            }
            if ui.button("Add colour stop").clicked() {
                let color = crate::gradient::sample(&self.gradient_stops, 0.5);
                self.gradient_stops
                    .push(crate::gradient::Stop { offset: 0.5, color });
            }
            ui.small("Drag on the canvas to apply.");
        }
        if matches!(self.tool, Tool::Wand | Tool::ColorRange) {
            ui.add(egui::Slider::new(&mut self.tolerance, 0..=255).text("Tolerance"));
            ui.checkbox(&mut self.sample_merged, "Sample merged");
        }
        if ui.button("Clear selection").clicked() {
            self.selection = None;
            self.invalidate_all();
        }
        ui.separator();
        ui.small("Space · Pan");
        ui.small("Scroll · Zoom");
        ui.small("Alt + Space + drag · Rotate");
        ui.small("H · Mirror");
    }

    pub fn dialogs(&mut self, ctx: &egui::Context) {
        if self.settings_open {
            self.settings_dialog(ctx);
        }
        self.swatch_dialog(ctx);
        if !self.rename_ids.is_empty() {
            let mut apply = false;
            let mut cancel = false;
            egui::Window::new("Rename layers")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    let multiple = self.rename_ids.len() > 1;
                    ui.label(if multiple {
                        "Name prefix"
                    } else {
                        "Layer name"
                    });
                    let mut output = egui::TextEdit::singleline(&mut self.rename_text).show(ui);
                    let response = output.response;
                    if self.rename_focus {
                        response.request_focus();
                        output
                            .state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(self.rename_text.chars().count()),
                            )));
                        output.state.store(ui.ctx(), response.id);
                        self.rename_focus = false;
                    }
                    if multiple {
                        ui.add(
                            egui::DragValue::new(&mut self.rename_start)
                                .range(0..=999999)
                                .prefix("Start "),
                        );
                        ui.label(format!(
                            "{} {}  …  {} {}",
                            self.rename_text,
                            self.rename_start,
                            self.rename_text,
                            self.rename_start as usize + self.rename_ids.len() - 1
                        ));
                    }
                    if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        apply = true;
                    }
                    ui.horizontal(|ui| {
                        apply |= ui
                            .add_enabled(
                                !self.rename_text.trim().is_empty(),
                                egui::Button::new("Rename"),
                            )
                            .clicked();
                        cancel |= ui.button("Cancel").clicked();
                    });
                });
            cancel |= ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if cancel {
                self.rename_ids.clear();
            } else if apply {
                self.apply_rename();
            }
        }

        if self.new_open {
            let mut open = true;
            egui::Window::new("New document")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.new_width)
                            .range(1..=MAX_SIDE)
                            .prefix("Width "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.new_height)
                            .range(1..=MAX_SIDE)
                            .prefix("Height "),
                    );
                    if ui.button("Create").clicked() {
                        if self.modified {
                            self.pending_document = Some(crate::app::PendingDocument::New);
                        } else {
                            self.create_document();
                        }
                        self.new_open = false;
                    }
                });
            if !open {
                self.new_open = false;
            }
        }
        if let Some(id) = self.pending_auto {
            egui::Window::new("Regenerate base?")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("Automatic generation will replace the current base colour pixels.");
                    ui.horizontal(|ui| {
                        if ui.button("Regenerate").clicked() {
                            self.select_only(id);
                            self.snapshot();
                            if let Some(Node {
                                content: Content::Hybrid(h),
                                ..
                            }) = self.doc.find_mut(id)
                            {
                                h.automatic = true;
                                h.regenerate();
                            }
                            self.invalidate_all();
                            self.pending_auto = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_auto = None;
                        }
                    });
                });
        }
        if let Some(id) = self.pending_base {
            egui::Window::new("Edit generated base?").collapsible(false).show(ctx, |ui| {
                ui.label("Editing the base disables automatic generation for this hybrid. Existing colour will be preserved.");
                ui.horizontal(|ui| {
                    if ui.button("Edit base").clicked() {
                        self.select_only(id);
                        self.snapshot();
                        if let Some(Node { content: Content::Hybrid(h), .. }) = self.doc.find_mut(id) {
                            h.automatic = false;
                        }
                        self.target = Target::Base; self.tool = Tool::Brush; self.pending_base = None;
                    }
                    if ui.button("Cancel").clicked() { self.pending_base = None; }
                });
            });
        }
        if self.pending_document.is_some() {
            egui::Window::new("Unsaved changes")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("Save your changes before continuing?");
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            self.save(false);
                            if !self.modified {
                                self.finish_pending(ctx);
                            }
                        }
                        if ui.button("Discard").clicked() {
                            self.finish_pending(ctx);
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_document = None;
                        }
                    });
                });
        }
        if let Some(message) = self.message.clone() {
            let now = ctx.input(|i| i.time);
            let since = match &self.message_since {
                Some((text, t)) if *text == message => *t,
                _ => {
                    self.message_since = Some((message.clone(), now));
                    now
                }
            };
            if now - since > 6.0 {
                self.message = None;
                self.message_since = None;
            } else {
                egui::Area::new(egui::Id::new("notification"))
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                    .show(ctx, |ui| {
                        egui::Frame::window(ui.style())
                            .shadow(egui::Shadow::NONE)
                            .corner_radius(0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(&message);
                                    if ui.button("×").clicked() {
                                        self.message = None;
                                    }
                                });
                            });
                    });
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    (6.0 - (now - since)).max(0.01),
                ));
            }
        } else {
            self.message_since = None;
        }
        if self.shortcuts_open {
            let mut open = true;
            egui::Window::new("Keyboard shortcuts")
                .open(&mut open)
                .default_height(360.0)
                .show(ctx, |ui| {
                    ui.label("Click a binding, then press a key combination. Escape cancels.");
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let mut remove = None;
                        let mut add = None;
                        for action in crate::app::Action::ALL {
                            ui.horizontal(|ui| {
                                ui.label(action.label());
                                if ui.small_button("+").clicked() {
                                    add = Some(action);
                                }
                            });
                            for (i, b) in self
                                .bindings
                                .iter()
                                .enumerate()
                                .filter(|(_, b)| b.action == action)
                            {
                                let label = format!(
                                    "{}{}{}{}",
                                    if b.ctrl { "Ctrl+" } else { "" },
                                    if b.shift { "Shift+" } else { "" },
                                    if b.alt { "Alt+" } else { "" },
                                    b.key
                                );
                                ui.horizontal(|ui| {
                                    if ui
                                        .button(if self.capture == Some(i) {
                                            "Press key…"
                                        } else {
                                            &label
                                        })
                                        .clicked()
                                    {
                                        self.capture = Some(i);
                                    }
                                    if ui.small_button("Remove").clicked() {
                                        remove = Some(i);
                                    }
                                });
                            }
                        }
                        if let Some(i) = remove {
                            self.bindings.remove(i);
                            self.capture = None;
                            self.save_bindings();
                        }
                        if let Some(action) = add {
                            self.bindings.push(crate::app::Binding {
                                action,
                                key: "Unbound".into(),
                                ctrl: false,
                                shift: false,
                                alt: false,
                            });
                            self.capture = Some(self.bindings.len() - 1);
                        }
                    });
                    ui.separator();
                    ui.heading("Mouse and wheel");
                    egui::ComboBox::from_id_salt("mouse-action")
                        .selected_text(self.mouse_draft_action.label())
                        .show_ui(ui, |ui| {
                            for a in crate::app::Action::ALL {
                                ui.selectable_value(&mut self.mouse_draft_action, a, a.label());
                            }
                        });
                    egui::ComboBox::from_id_salt("mouse-trigger")
                        .selected_text(format!("{:?}", self.mouse_draft_trigger))
                        .show_ui(ui, |ui| {
                            for t in crate::app::MouseTrigger::ALL {
                                ui.selectable_value(
                                    &mut self.mouse_draft_trigger,
                                    t,
                                    format!("{t:?}"),
                                );
                            }
                        });
                    if ui.button("Add mouse binding").clicked() {
                        self.mouse_bindings.push(crate::app::MouseBinding {
                            action: self.mouse_draft_action,
                            trigger: self.mouse_draft_trigger,
                            ctrl: false,
                            shift: false,
                            alt: false,
                        });
                        self.save_mouse_bindings();
                    }
                    let mut remove_mouse = None;
                    let mut mouse_changed = false;
                    for (i, b) in self.mouse_bindings.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{:?} · {}", b.trigger, b.action.label()));
                            mouse_changed |= ui.checkbox(&mut b.ctrl, "Ctrl").changed();
                            mouse_changed |= ui.checkbox(&mut b.shift, "Shift").changed();
                            mouse_changed |= ui.checkbox(&mut b.alt, "Alt").changed();
                            if ui.small_button("−").clicked() {
                                remove_mouse = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove_mouse {
                        self.mouse_bindings.remove(i);
                        mouse_changed = true;
                    }
                    if mouse_changed {
                        self.save_mouse_bindings();
                    }
                });
            if !open {
                self.shortcuts_open = false;
                self.capture = None;
            }
        }
        if self.effects_open {
            self.effects_dialog(ctx);
        }
    }

    fn effects_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new("Layer effects")
            .open(&mut open)
            .default_width(340.0)
            .default_height(420.0)
            .show(ctx, |ui| {
                egui::ScrollArea::both()
                    .id_salt("layer-effects-scroll")
                    .show(ui, |ui| {
                        ui.set_min_width(390.0);
                        let Some(node) = self.doc.find(self.selected) else {
                            ui.label("Select a layer.");
                            return;
                        };
                        ui.label(&node.name);
                        egui::ComboBox::from_id_salt("add-effect")
                            .selected_text("Add effect")
                            .show_ui(ui, |ui| {
                                for kind in [
                                    EffectKind::ColorHalftone,
                                    EffectKind::Screentone,
                                    EffectKind::Blur,
                                    EffectKind::Pixelate,
                                    EffectKind::Noise,
                                    EffectKind::BrightnessContrast,
                                    EffectKind::Invert,
                                    EffectKind::Desaturate,
                                ] {
                                    if ui.selectable_label(false, format!("{kind:?}")).clicked() {
                                        self.snapshot();
                                        if let Some(n) = self.doc.find_mut(self.selected) {
                                            n.effects.push(Effect::new(kind));
                                        }
                                        self.invalidate_all();
                                        ui.close();
                                    }
                                }
                            });
                        if ui.button("Render all effects").clicked() {
                            self.snapshot();
                            let (w, h) = (self.doc.width, self.doc.height);
                            if let Some(n) = self.doc.find_mut(self.selected) {
                                render::render_effects(n, w, h);
                            }
                            self.invalidate_all();
                        }
                        if ui.button("Render effects on all layers").clicked() {
                            self.snapshot();
                            let (w, h) = (self.doc.width, self.doc.height);
                            render::render_all_effects(&mut self.doc.nodes, w, h);
                            self.invalidate_all();
                        }
                        let count = self.doc.find(self.selected).map_or(0, |n| n.effects.len());
                        let mut remove = None;
                        let mut swap = None;
                        let (w, h) = (self.doc.width, self.doc.height);
                        let mut needs_refresh = false;
                        if let Some(n) = self.doc.find_mut(self.selected) {
                            for (i, e) in n.effects.iter_mut().enumerate() {
                                let mut changed = false;
                                egui::CollapsingHeader::new(format!("{} · {:?}", i + 1, e.kind))
                                    .id_salt(i)
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        changed |= ui.checkbox(&mut e.enabled, "Enabled").changed();
                                        changed |=
                                            ui.checkbox(&mut e.live, "Live rendering").changed();
                                        changed |= ui
                                            .add(
                                                egui::Slider::new(&mut e.opacity, 0.0..=1.0)
                                                    .text("Opacity"),
                                            )
                                            .changed();
                                        changed |= ui
                                            .add(
                                                egui::Slider::new(&mut e.size, 0.5..=24.0)
                                                    .text("Size"),
                                            )
                                            .changed();
                                        changed |= ui
                                            .add(
                                                egui::Slider::new(&mut e.angle, 0.0..=180.0)
                                                    .text("Angle"),
                                            )
                                            .changed();
                                        changed |= ui
                                            .add(
                                                egui::Slider::new(&mut e.spacing, 2.0..=40.0)
                                                    .text("Spacing"),
                                            )
                                            .changed();
                                        if e.kind == EffectKind::ColorHalftone {
                                            for (channel, name) in
                                                ["Cyan", "Magenta", "Yellow", "Black"]
                                                    .into_iter()
                                                    .enumerate()
                                            {
                                                ui.horizontal(|ui| {
                                                    changed |= ui
                                                        .checkbox(&mut e.channels[channel], name)
                                                        .changed();
                                                    changed |= ui
                                                        .add(
                                                            egui::DragValue::new(
                                                                &mut e.channel_angles[channel],
                                                            )
                                                            .range(0.0..=180.0)
                                                            .suffix("°"),
                                                        )
                                                        .changed();
                                                });
                                            }
                                        }
                                        ui.horizontal(|ui| {
                                            if ui.button("Mask").clicked() {
                                                if e.mask.is_none() {
                                                    e.mask = Some(Image::new(w, h, [255; 4]));
                                                }
                                                self.target = Target::EffectMask(i);
                                                self.tool = Tool::Brush;
                                                changed = true;
                                            }
                                            if ui.button("Remove").clicked() {
                                                remove = Some(i);
                                            }
                                            if i > 0 && ui.button("↑").clicked() {
                                                swap = Some((i, i - 1));
                                            }
                                        });
                                    });
                                if changed {
                                    self.modified = true;
                                    needs_refresh = true;
                                }
                            }
                            if let Some(i) = remove.filter(|i| *i < count) {
                                n.effects.remove(i);
                                self.modified = true;
                                self.target = Target::Content;
                                needs_refresh = true;
                            }
                            if let Some((a, b)) = swap {
                                n.effects.swap(a, b);
                                self.modified = true;
                                self.target = Target::Content;
                                needs_refresh = true;
                            }
                        }
                        if needs_refresh {
                            self.invalidate_all();
                        }
                    });
            });
        self.effects_open = open;
    }
}

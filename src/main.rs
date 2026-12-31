mod app;
mod blend;
mod canvas;
mod color_ui;
mod gradient;
mod layer_ui;
mod model;
mod panels;
mod raster;
mod region;
mod render;

use app::Jdi;
use eframe::egui;

impl eframe::App for Jdi {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.modified && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_document = Some(app::PendingDocument::Close);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            self.toggle_fullscreen(ctx);
        }
        self.update_zoom(ctx);
        self.keyboard(ctx);
        self.rebuild(ctx);
        self.top_bar(ctx);
        self.side_panels(ctx);
        if ctx.input(|i| i.pointer.any_released())
            && let Some(layers) = self.dock_drag.take()
            && !self.locked
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
        {
            let left = pos.x < ctx.available_rect().center().x;
            self.layers_left = if layers { left } else { !left };
            self.save_view_preferences();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.canvas(ui));
        self.dialogs(ctx);
        if self.dirty {
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 850.0])
            .with_min_inner_size([800.0, 550.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Just Draw It",
        options,
        Box::new(|creation| {
            creation.egui_ctx.all_styles_mut(|style| {
                let zero = egui::CornerRadius::ZERO;
                style.visuals.window_corner_radius = zero;
                style.visuals.window_shadow = egui::Shadow::NONE;
                style.visuals.popup_shadow = egui::Shadow::NONE;
                style.visuals.menu_corner_radius = zero;
                let widgets = &mut style.visuals.widgets;
                for widget in [
                    &mut widgets.noninteractive,
                    &mut widgets.inactive,
                    &mut widgets.hovered,
                    &mut widgets.active,
                    &mut widgets.open,
                ] {
                    widget.corner_radius = zero;
                }
                style.visuals.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.35 };
            });
            Ok(Box::<Jdi>::default())
        }),
    )
}

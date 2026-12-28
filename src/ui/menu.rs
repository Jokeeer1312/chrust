//! La columna de "⋯". Es un panel y no un menú desplegable porque el WebView2
//! es una ventana nativa y lo taparía.

use super::Actions;
use crate::app::ChrustApp;
use crate::pages_internal::Page;
use crate::style::*;
use eframe::egui::{self, Align2, FontId, Margin, Rounding, Sense};

const WIDTH: f32 = 230.0;

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    if app.menu_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.menu_open = false;
    }
    if !app.menu_open {
        return;
    }
    egui::SidePanel::right("menu")
        .exact_width(WIDTH)
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(pal().top)
                .inner_margin(Margin::symmetric(8.0, 10.0)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if item(ui, "Nueva pestaña", "Ctrl+T") {
                actions.new_tab = true;
            }
            if item(ui, "Inicio", "") {
                actions.go_home = true;
            }
            ui.separator();
            for (page, keys) in [
                (Page::History, "Ctrl+H"),
                (Page::Bookmarks, "Ctrl+Mayús+O"),
                (Page::Downloads, "Ctrl+J"),
                (Page::Settings, ""),
            ] {
                if item(ui, page.title(), keys) {
                    actions.open_page = Some(page);
                }
            }
        });
}

fn item(ui: &mut egui::Ui, label: &str, keys: &str) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), pal().hover);
    }
    ui.painter().text(
        rect.left_center() + egui::vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        pal().text,
    );
    ui.painter().text(
        rect.right_center() - egui::vec2(10.0, 0.0),
        Align2::RIGHT_CENTER,
        keys,
        FontId::proportional(11.5),
        pal().muted,
    );
    response.clicked()
}

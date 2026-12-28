//! Ventana sin el marco de Windows: botones de título, arrastre y redimensión.

use crate::style::*;
use eframe::egui::{
    self, viewport::ResizeDirection, Color32, CursorIcon, Rounding, Sense, Stroke, ViewportCommand,
};

/// Franja de los bordes desde la que se puede redimensionar. El WebView2 tiene
/// que quedar por dentro, o se queda él con el ratón.
pub(crate) const RESIZE_MARGIN: f32 = 5.0;

pub(crate) fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// Zona vacía de la fila superior: arrastrar mueve la ventana y el doble clic la
/// maximiza. Hay que llamarlo antes de pintar los widgets que van encima.
pub(crate) fn drag_area(ui: &mut egui::Ui, height: f32) {
    let screen = ui.ctx().screen_rect();
    let rect = egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), height));
    let response = ui.interact(rect, egui::Id::new("titlebar"), Sense::click_and_drag());
    if response.double_clicked() {
        let maximized = is_maximized(ui.ctx());
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

#[derive(Clone, Copy)]
enum Caption {
    Minimize,
    Maximize,
    Close,
}

/// Minimizar, maximizar y cerrar. Se llama dentro de un layout de derecha a
/// izquierda, por eso el primero es el de cerrar.
pub(crate) fn caption_buttons(ui: &mut egui::Ui) {
    let maximized = is_maximized(ui.ctx());
    if caption_button(ui, Caption::Close, maximized, "Cerrar") {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
    let label = if maximized { "Restaurar" } else { "Maximizar" };
    if caption_button(ui, Caption::Maximize, maximized, label) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if caption_button(ui, Caption::Minimize, maximized, "Minimizar") {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

fn caption_button(ui: &mut egui::Ui, kind: Caption, maximized: bool, tooltip: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(44.0, 32.0), Sense::click());
    let hovered = response.hovered();
    if hovered {
        let fill = match kind {
            Caption::Close => Color32::from_rgb(232, 17, 35),
            _ => pal().hover,
        };
        ui.painter().rect_filled(rect, Rounding::ZERO, fill);
    }

    // Se dibujan a mano para no depender de la fuente de iconos.
    let stroke = Stroke::new(1.0_f32, if hovered && matches!(kind, Caption::Close) {
        Color32::WHITE
    } else {
        pal().text
    });
    let c = rect.center();
    let p = ui.painter();
    match kind {
        Caption::Minimize => {
            p.line_segment(
                [c + egui::vec2(-5.0, 0.0), c + egui::vec2(5.0, 0.0)],
                stroke,
            );
        }
        Caption::Maximize if maximized => {
            let front = egui::Rect::from_min_size(c + egui::vec2(-5.0, -3.0), egui::vec2(8.0, 8.0));
            p.rect_stroke(front, Rounding::ZERO, stroke);
            p.line_segment(
                [c + egui::vec2(-3.0, -5.0), c + egui::vec2(5.0, -5.0)],
                stroke,
            );
            p.line_segment(
                [c + egui::vec2(5.0, -5.0), c + egui::vec2(5.0, 3.0)],
                stroke,
            );
        }
        Caption::Maximize => {
            let square = egui::Rect::from_center_size(c, egui::vec2(10.0, 10.0));
            p.rect_stroke(square, Rounding::ZERO, stroke);
        }
        Caption::Close => {
            p.line_segment(
                [c + egui::vec2(-5.0, -5.0), c + egui::vec2(5.0, 5.0)],
                stroke,
            );
            p.line_segment(
                [c + egui::vec2(-5.0, 5.0), c + egui::vec2(5.0, -5.0)],
                stroke,
            );
        }
    }

    super::widgets::hint(response, tooltip).clicked()
}

/// Sin marco, Windows no ofrece bordes para redimensionar: se hacen aquí.
pub(crate) fn resize_edges(ctx: &egui::Context) {
    if is_maximized(ctx) {
        return;
    }
    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    let west = pos.x <= screen.left() + RESIZE_MARGIN;
    let east = pos.x >= screen.right() - RESIZE_MARGIN;
    let north = pos.y <= screen.top() + RESIZE_MARGIN;
    let south = pos.y >= screen.bottom() - RESIZE_MARGIN;

    let (direction, cursor) = match (north, south, west, east) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (true, _, _, true) => (ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (_, true, true, _) => (ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (true, ..) => (ResizeDirection::North, CursorIcon::ResizeNorth),
        (_, true, ..) => (ResizeDirection::South, CursorIcon::ResizeSouth),
        (_, _, true, _) => (ResizeDirection::West, CursorIcon::ResizeWest),
        (_, _, _, true) => (ResizeDirection::East, CursorIcon::ResizeEast),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

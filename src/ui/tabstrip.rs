//! Fila superior: las pestañas y los botones de la ventana.

use super::column::Column;
use super::widgets::{elided, hint, paint_favicon, paint_spinner, paint_texture};
use super::{drop_slot, window, Actions};
use crate::app::ChrustApp;
use crate::style::*;
use eframe::egui::{
    self, Align, FontId, Layout, Margin, Pos2, Rect, Rounding, Sense, Stroke,
};

const HEIGHT: f32 = 40.0;
const TAB_MAX_WIDTH: f32 = 232.0;
const TAB_HEIGHT: f32 = 34.0;
const PLUS_WIDTH: f32 = 32.0;
const RADIUS: f32 = 10.0;

pub(crate) fn show(app: &ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    egui::TopBottomPanel::top("tabstrip")
        .exact_height(HEIGHT)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(pal().bar).inner_margin(Margin {
            left: 10.0,
            right: 0.0,
            top: HEIGHT - TAB_HEIGHT,
            bottom: 0.0,
        }))
        .show(ctx, |ui| {
            window::drag_area(ui, HEIGHT);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    window::caption_buttons(ui);
                    // Siempre queda un hueco del que tirar para mover la ventana.
                    ui.add_space(28.0);
                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                        tabs(app, ui, actions);
                    });
                });
            });
        });
}

/// Las pestañas (clic para cambiar, aspa o botón central para cerrar, botón
/// derecho para más opciones y arrastrar para ordenarlas) y el "+".
fn tabs(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let count = app.tabs.list.len();
    let room = ui.available_width() - PLUS_WIDTH - 4.0;
    let width = (room / count.max(1) as f32).clamp(1.0, TAB_MAX_WIDTH).floor();
    let origin = ui.cursor().min;
    let rects: Vec<Rect> = (0..count)
        .map(|index| {
            let min = origin + egui::vec2(index as f32 * width, 0.0);
            Rect::from_min_size(min, egui::vec2(width, TAB_HEIGHT))
        })
        .collect();
    ui.allocate_exact_size(egui::vec2(width * count as f32, TAB_HEIGHT), Sense::hover());

    let hovered: Vec<bool> = rects.iter().map(|rect| ui.rect_contains_pointer(*rect)).collect();
    // Raya entre dos pestañas en reposo.
    for index in 1..count {
        let quiet = |i: usize| i != app.tabs.active && !hovered[i];
        if quiet(index) && quiet(index - 1) {
            let rect = rects[index];
            ui.painter().vline(
                rect.left(),
                egui::Rangef::new(rect.center().y - 9.0, rect.center().y + 7.0),
                Stroke::new(1.0_f32, pal().border),
            );
        }
    }
    let pointer = ui.input(|i| i.pointer.interact_pos());
    for (index, rect) in rects.iter().enumerate() {
        let drag = tab(app, ui, actions, index, *rect, hovered[index]);
        let slot = pointer.and_then(|pos| drop_slot(&rects, pos.x));
        if let (Some(drag), Some((slot, edge))) = (drag, slot) {
            if drag.dragged_by(egui::PointerButton::Primary) {
                ui.painter().vline(
                    edge,
                    rect.y_range().shrink(6.0),
                    Stroke::new(2.0_f32, pal().accent),
                );
            } else if drag.drag_stopped_by(egui::PointerButton::Primary) {
                actions.move_tab = Some((index, slot));
            }
        }
    }

    ui.add_space(4.0);
    let (rect, plus) = ui.allocate_exact_size(egui::vec2(PLUS_WIDTH, TAB_HEIGHT), Sense::click());
    let c = rect.center() - egui::vec2(0.0, 1.0);
    if plus.hovered() {
        ui.painter().circle_filled(c, 14.0, pal().hover);
    }
    let stroke = Stroke::new(1.3_f32, pal().text);
    ui.painter()
        .line_segment([c - egui::vec2(5.0, 0.0), c + egui::vec2(5.0, 0.0)], stroke);
    ui.painter()
        .line_segment([c - egui::vec2(0.0, 5.0), c + egui::vec2(0.0, 5.0)], stroke);
    if hint(plus, "Nueva pestaña (Ctrl+T)").clicked() {
        actions.new_tab = true;
    }
}

/// Pinta una pestaña. Devuelve su respuesta si se está arrastrando.
fn tab(
    app: &ChrustApp,
    ui: &mut egui::Ui,
    actions: &mut Actions,
    index: usize,
    rect: Rect,
    hovered: bool,
) -> Option<egui::Response> {
    let tab = &app.tabs.list[index];
    let active = index == app.tabs.active;
    let page = app.page.filter(|_| active);
    let (title, url) = match page {
        Some(page) => (page.title(), page.url()),
        None => (tab.title.as_str(), tab.url.as_str()),
    };
    // Con una sola, arrastrarla mueve la ventana, como en Chrome.
    let sense = if app.tabs.list.len() > 1 {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, ui.id().with(("pestana", tab.id)), sense);
    if active {
        paint_active(ui, rect);
    } else if hovered {
        let inner = Rect::from_min_max(rect.min + egui::vec2(2.0, 0.0), rect.max - egui::vec2(2.0, 5.0));
        ui.painter()
            .rect_filled(inner, Rounding::same(8.0), pal().hover);
    }

    // Muy estrechas solo enseñan el icono (y la activa, el aspa).
    let show_close = width_allows_close(rect.width(), active, hovered);
    let middle = rect.center().y - 1.0;
    let close_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 17.0, middle),
        egui::vec2(20.0, 20.0),
    );
    if rect.width() >= 44.0 || !show_close {
        let x = (rect.left() + 21.0).min(rect.center().x);
        let icon = Rect::from_center_size(egui::pos2(x, middle), egui::vec2(18.0, 18.0));
        if tab.loading && page.is_none() {
            let time = ui.input(|i| i.time);
            paint_spinner(ui, icon.center(), 6.0, pal().accent, time);
        } else {
            match tab.icon.as_ref().filter(|_| page.is_none()) {
                Some(texture) => paint_texture(ui, texture, icon),
                None => paint_favicon(ui, &app.icons, url, icon),
            }
        }
        let left = icon.right() + 8.0;
        let right = if show_close {
            close_rect.left() - 2.0
        } else {
            rect.right() - 10.0
        };
        if right - left > 12.0 {
            let color = if active { pal().text } else { pal().muted };
            let galley = elided(ui, title, FontId::proportional(12.5), color, right - left);
            let top = middle - galley.size().y / 2.0;
            ui.painter().galley(egui::pos2(left, top), galley, color);
        }
    }

    let mut closed = response.middle_clicked();
    if show_close {
        let close = ui.interact(close_rect, ui.id().with(("cerrar", tab.id)), Sense::click());
        if close.hovered() {
            let fill = if active { pal().hover } else { pal().border };
            ui.painter().circle_filled(close_rect.center(), 9.0, fill);
        }
        let color = if close.hovered() { pal().text } else { pal().muted };
        let stroke = Stroke::new(1.2_f32, color);
        let c = close_rect.center();
        for dx in [-3.5, 3.5] {
            ui.painter()
                .line_segment([c + egui::vec2(-dx, -3.5), c + egui::vec2(dx, 3.5)], stroke);
        }
        closed |= close.clicked();
    }

    if closed {
        actions.close_tab = Some(tab.id);
    } else if response.clicked() {
        actions.select_tab = Some(tab.id);
    } else if response.secondary_clicked() {
        actions.toggle_column = Some(Column::Tab(tab.id));
    }
    let moving = response.dragged() || response.drag_stopped();
    let response = hint(response, title);
    moving.then_some(response)
}

fn width_allows_close(width: f32, active: bool, hovered: bool) -> bool {
    width >= 72.0 && (active || hovered) || active && width >= 24.0
}

/// La activa se une a la barra de abajo con dos curvas, como en Chrome.
fn paint_active(ui: &egui::Ui, rect: Rect) {
    let rounding = Rounding {
        nw: RADIUS,
        ne: RADIUS,
        sw: 0.0,
        se: 0.0,
    };
    ui.painter().rect_filled(rect, rounding, pal().top);
    let foot = 7.0;
    for (corner, side) in [(rect.left_bottom(), -1.0), (rect.right_bottom(), 1.0)] {
        let square = Rect::from_two_pos(corner, corner + egui::vec2(side * foot, -foot));
        ui.painter().rect_filled(square, Rounding::ZERO, pal().top);
        let center: Pos2 = corner + egui::vec2(side * foot, -foot);
        ui.painter()
            .with_clip_rect(square)
            .circle_filled(center, foot, pal().bar);
    }
}

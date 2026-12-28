//! Fila superior: pestañas e interruptor de Chrust Shield.

use super::widgets::{favicon_tile, paint_spinner, truncate_title};
use super::{window, Actions};
use crate::app::ChrustApp;
use crate::style::*;
use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, Rounding, Sense, Stroke};

pub(crate) fn show(app: &ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    egui::TopBottomPanel::top("tabstrip")
        .exact_height(36.0)
        .frame(egui::Frame::none().fill(pal().bar).inner_margin(Margin {
            left: 8.0,
            right: 6.0,
            top: 6.0,
            bottom: 0.0,
        }))
        .show(ctx, |ui| {
            window::drag_area(ui, 36.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    window::caption_buttons(ui);
                    // Las pestañas ocupan lo que queda a la izquierda.
                    ui.add_space(24.0);
                    ui.with_layout(Layout::left_to_right(Align::Max), |ui| {
                        tabs(app, ui, actions);
                    });
                });
            });
        });
}

const TAB_MAX_WIDTH: f32 = 220.0;
const TAB_HEIGHT: f32 = 30.0;
const PLUS_WIDTH: f32 = 28.0;

/// Las pestañas (clic para cambiar, aspa o botón central para cerrar) y el "+".
fn tabs(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    ui.spacing_mut().item_spacing.x = 2.0;
    let count = app.tabs.list.len() as f32;
    let room = ui.available_width() - PLUS_WIDTH - 2.0 * count - 8.0;
    let width = (room / count).clamp(1.0, TAB_MAX_WIDTH);
    let time = ui.input(|i| i.time);

    for (index, tab) in app.tabs.list.iter().enumerate() {
        let active = index == app.tabs.active;
        let (title, url) = match app.page.filter(|_| active) {
            Some(page) => (page.title(), page.url()),
            None => (tab.title.as_str(), tab.url.as_str()),
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, TAB_HEIGHT), Sense::click());
        let hovered = ui.rect_contains_pointer(rect);
        if active || hovered {
            let rounding = Rounding {
                nw: 10.0,
                ne: 10.0,
                sw: 0.0,
                se: 0.0,
            };
            let fill = if active { pal().top } else { pal().field };
            ui.painter().rect_filled(rect, rounding, fill);
        }

        // Muy estrechas solo enseñan el icono (y la activa, el aspa).
        let show_close = width >= 64.0 && (active || hovered) || active && width >= 24.0;
        let close_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 13.0, rect.center().y),
            egui::vec2(18.0, 18.0),
        );

        if width >= 44.0 {
            let tile = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 18.0, rect.center().y),
                egui::vec2(18.0, 18.0),
            );
            if tab.loading && !(active && app.page.is_some()) {
                paint_spinner(ui, tile.center(), 5.2, pal().accent, time);
            } else {
                let (letter, color) = favicon_tile(url);
                let painter = ui.painter();
                painter.rect_filled(tile, Rounding::same(5.0), color);
                painter.text(
                    tile.center(),
                    Align2::CENTER_CENTER,
                    letter,
                    semibold_font(10.5),
                    Color32::WHITE,
                );
            }
            let text_rect = egui::Rect::from_min_max(
                egui::pos2(tile.right() + 7.0, rect.top()),
                egui::pos2(
                    if show_close {
                        close_rect.left() - 2.0
                    } else {
                        rect.right() - 6.0
                    },
                    rect.bottom(),
                ),
            );
            ui.painter().with_clip_rect(text_rect).text(
                text_rect.left_center(),
                Align2::LEFT_CENTER,
                truncate_title(title, 46),
                semibold_font(13.0),
                if active { pal().text } else { pal().muted },
            );
        }

        let mut closed = response.middle_clicked();
        if show_close {
            let close = ui.interact(close_rect, ui.id().with(("close", tab.id)), Sense::click());
            if close.hovered() {
                ui.painter()
                    .rect_filled(close_rect, Rounding::same(5.0), pal().hover);
            }
            let stroke = Stroke::new(1.0_f32, if close.hovered() { pal().text } else { pal().muted });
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
        }
        response.on_hover_text(title);
    }

    let (rect, plus) = ui.allocate_exact_size(egui::vec2(PLUS_WIDTH, TAB_HEIGHT), Sense::click());
    if plus.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(2.0), Rounding::same(8.0), pal().field);
    }
    let stroke = Stroke::new(1.3_f32, pal().text);
    let c = rect.center();
    ui.painter()
        .line_segment([c - egui::vec2(5.0, 0.0), c + egui::vec2(5.0, 0.0)], stroke);
    ui.painter()
        .line_segment([c - egui::vec2(0.0, 5.0), c + egui::vec2(0.0, 5.0)], stroke);
    if plus.on_hover_text("Nueva pestaña (Ctrl+T)").clicked() {
        actions.new_tab = true;
    }
}

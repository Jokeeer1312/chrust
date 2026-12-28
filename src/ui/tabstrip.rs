//! Fila superior: pestañas e interruptor de Chrust Shield.

use super::widgets::{favicon_tile, paint_spinner, shield_pill, truncate_title};
use super::{window, Actions};
use crate::app::ChrustApp;
use crate::style::*;
use crate::VERSION;
use eframe::egui::{
    self, Align, Align2, Color32, Layout, Margin, RichText, Rounding, Sense, Stroke,
};

pub(crate) fn show(app: &ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    let excepted = app.site_excepted();
    let shield_enabled = app.shield_enabled && !excepted;
    let blocked_count = app.blocked_count;
    let cookies_rejected = app.cookies_rejected;
    let shield_hover = match &app.shield_notice {
            Some(err) => format!("Aviso de Chrust Shield: {err}"),
            None => format!(
                "Chrust Shield (estilo uBlock Origin)\n{} reglas de red · {} filtros cosméticos\nAuto-rechazo de cookies y salto de anuncios de YouTube activos.\nHaz clic para {}.",
                app.shield.rules.stats.network_rules,
                app.shield.rules.stats.cosmetic_rules,
                match (app.shield_enabled, app.current_site(), excepted) {
                    (false, ..) => "activar la protección",
                    (true, Some(_), false) => "desactivarlo en este sitio",
                    (true, Some(_), true) => "volver a activarlo en este sitio",
                    (true, None, _) => "desactivar la protección en todos los sitios",
                }
            ),
        };

    // ---------- Fila 1: pestaña + estado de protección ----------
    egui::TopBottomPanel::top("tabstrip")
        .exact_height(36.0)
        .frame(egui::Frame::none().fill(TAB_BAR).inner_margin(Margin {
            left: 12.0,
            right: 6.0,
            top: 6.0,
            bottom: 0.0,
        }))
        .show(ctx, |ui| {
            window::drag_area(ui, 36.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Marca de la aplicación
                let (logo_rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
                let lp = ui.painter();
                lp.rect_filled(logo_rect, Rounding::same(7.0), ACCENT);
                lp.text(
                    logo_rect.center() + egui::vec2(0.0, -0.5),
                    Align2::CENTER_CENTER,
                    "C",
                    bold_font(13.0),
                    Color32::WHITE,
                );

                // Lado derecho: botones de ventana, versión e interruptor de Chrust Shield
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    window::caption_buttons(ui);
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(format!("v{VERSION}"))
                            .font(semibold_font(11.0))
                            .color(MUTED.gamma_multiply(0.75)),
                    );
                    if shield_pill(
                        ui,
                        shield_enabled,
                        blocked_count,
                        cookies_rejected,
                        &shield_hover,
                    ) {
                        actions.toggle_shield = true;
                    }

                    // Las pestañas ocupan lo que queda a la izquierda.
                    ui.add_space(8.0);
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
            let fill = if active { PANEL_BG } else { SURFACE };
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
                paint_spinner(ui, tile.center(), 5.2, ACCENT_SOFT, time);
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
                if active { TEXT } else { MUTED },
            );
        }

        let mut closed = response.middle_clicked();
        if show_close {
            let close = ui.interact(close_rect, ui.id().with(("close", tab.id)), Sense::click());
            if close.hovered() {
                ui.painter()
                    .rect_filled(close_rect, Rounding::same(5.0), SURFACE_HOVER);
            }
            let stroke = Stroke::new(1.0_f32, if close.hovered() { TEXT } else { MUTED });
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
            .rect_filled(rect.shrink(2.0), Rounding::same(8.0), SURFACE);
    }
    let stroke = Stroke::new(1.3_f32, TEXT);
    let c = rect.center();
    ui.painter()
        .line_segment([c - egui::vec2(5.0, 0.0), c + egui::vec2(5.0, 0.0)], stroke);
    ui.painter()
        .line_segment([c - egui::vec2(0.0, 5.0), c + egui::vec2(0.0, 5.0)], stroke);
    if plus.on_hover_text("Nueva pestaña (Ctrl+T)").clicked() {
        actions.new_tab = true;
    }
}

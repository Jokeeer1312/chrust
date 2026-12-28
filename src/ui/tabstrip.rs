//! Fila superior: pestaña e interruptor de Chrust Shield.

use super::widgets::{favicon_tile, paint_spinner, shield_pill, truncate_title};
use super::{window, Actions};
use crate::app::ChrustApp;
use crate::style::*;
use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, RichText, Rounding, Sense};

pub(crate) fn show(app: &ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    let time = ctx.input(|i| i.time);
    let tab_title = truncate_title(app.display_title(), 46);
    let (favicon_letter, favicon_color) = favicon_tile(app.display_url());
    let shield_enabled = app.shield_enabled;
    let blocked_count = app.blocked_count;
    let cookies_rejected = app.cookies_rejected;
    let loading = app.loading && !app.settings_open;
    let shield_hover = match &app.shield_notice {
            Some(err) => format!("Aviso de Chrust Shield: {err}"),
            None => format!(
                "Chrust Shield (estilo uBlock Origin)\n{} reglas de red · {} filtros cosméticos\nAuto-rechazo de cookies y salto de anuncios de YouTube activos.\nHaz clic para {}.",
                app.shield.rules.stats.network_rules,
                app.shield.rules.stats.cosmetic_rules,
                if shield_enabled {
                    "desactivar la protección"
                } else {
                    "activar la protección"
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

                // Pestaña activa (se funde con la barra de herramientas)
                egui::Frame::none()
                    .fill(PANEL_BG)
                    .rounding(Rounding {
                        nw: 10.0,
                        ne: 10.0,
                        sw: 0.0,
                        se: 0.0,
                    })
                    .inner_margin(Margin {
                        left: 11.0,
                        right: 18.0,
                        top: 6.0,
                        bottom: 6.0,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let (tile, _) =
                                ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                            if loading {
                                paint_spinner(ui, tile.center(), 5.2, ACCENT_SOFT, time);
                            } else {
                                let p = ui.painter();
                                p.rect_filled(tile, Rounding::same(5.0), favicon_color);
                                p.text(
                                    tile.center(),
                                    Align2::CENTER_CENTER,
                                    favicon_letter,
                                    semibold_font(10.5),
                                    Color32::WHITE,
                                );
                            }
                            ui.label(
                                RichText::new(tab_title.clone())
                                    .font(semibold_font(13.0))
                                    .color(TEXT),
                            );
                        });
                    });

                // Lado derecho: botones de ventana, versión e interruptor de Chrust Shield
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    window::caption_buttons(ui);
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new("v0.1")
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
                });
            });
        });
}

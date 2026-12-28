//! Barra de estado inferior.

use super::widgets::{paint_shield, truncate_title};
use crate::app::ChrustApp;
use crate::style::*;
use eframe::egui::{self, Align, Color32, FontId, Layout, Margin, RichText, Sense};

pub(crate) fn show(app: &ChrustApp, ctx: &egui::Context) -> egui::Rect {
    let time = ctx.input(|i| i.time);
    let excepted = app.site_excepted();
    let shield_enabled = app.shield_enabled && !excepted;
    let blocked_count = app.blocked_count;
    let cookies_rejected = app.cookies_rejected;
    let loading = app.loading();

    // ---------- Barra de estado (abajo) ----------
    let status_resp = egui::TopBottomPanel::bottom("status")
        .exact_height(27.0)
        .frame(egui::Frame::none().fill(TAB_BAR).inner_margin(Margin {
            left: 14.0,
            right: 14.0,
            top: 0.0,
            bottom: 0.0,
        }))
        .show(ctx, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                // Indicador de estado
                let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
                if loading {
                    let pulse = 0.55 + 0.45 * ((time * 5.0).sin() * 0.5 + 0.5) as f32;
                    ui.painter().circle_filled(
                        dot_rect.center(),
                        3.5,
                        ACCENT.gamma_multiply(pulse),
                    );
                } else {
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.5, GREEN_DIM);
                }
                ui.add_space(4.0);

                let label = if let Some(err) = &app.webview_error {
                    format!("Error del motor web: {err}")
                } else if let Some(notice) = &app.shield_notice {
                    format!("Chrust Shield: {notice}")
                } else if let Some(notice) = &app.notice {
                    notice.clone()
                } else if loading {
                    format!("Cargando…  {}", truncate_title(&app.display_url(), 84))
                } else {
                    format!("Listo  ·  {}", truncate_title(&app.display_url(), 84))
                };
                ui.label(
                    RichText::new(label)
                        .font(FontId::proportional(12.0))
                        .color(MUTED),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let stats = if shield_enabled {
                        format!(
                            "{} bloqueados · {} cookies rechazados",
                            blocked_count, cookies_rejected
                        )
                    } else {
                        if excepted {
                            "Protección desactivada en este sitio".to_string()
                        } else {
                            "Protección desactivada".to_string()
                        }
                    };
                    let stats_color = if shield_enabled {
                        Color32::from_rgb(120, 170, 150)
                    } else {
                        MUTED.gamma_multiply(0.85)
                    };
                    ui.label(
                        RichText::new(stats)
                            .font(semibold_font(11.5))
                            .color(stats_color),
                    );
                    // Mini escudo vectorial
                    let (shield_rect, _) =
                        ui.allocate_exact_size(egui::vec2(13.0, 13.0), Sense::hover());
                    paint_shield(
                        ui.painter(),
                        shield_rect.center(),
                        12.5,
                        if shield_enabled { GREEN_DIM } else { MUTED },
                        shield_enabled,
                    );
                });
            });
        });

    status_resp.response.rect
}

//! Área central: la ocupa el WebView2; aquí solo se pinta la carga o el error.

use super::window::{is_maximized, RESIZE_MARGIN};
use super::Actions;
use crate::app::ChrustApp;
use crate::pages_internal::Page;
use crate::style::*;
use eframe::egui::{self, RichText};

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) -> egui::Rect {
    // ---------- Área de la página (la ocupa el WebView2 nativo) ----------
    let mut content_rect = egui::Rect::NOTHING;
    egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal().bg))
            .show(ctx, |ui| {
                content_rect = ui.available_rect_before_wrap();
            // Sin maximizar, los lados quedan libres para redimensionar.
            if !is_maximized(ctx) {
                content_rect = content_rect.shrink2(egui::vec2(RESIZE_MARGIN, 0.0));
            }

                if let Some(page) = app.page {
                    match page {
                        Page::Settings => super::settings::show(app, ui, actions),
                        Page::History => super::panels::history(app, ui, actions),
                        Page::Bookmarks => super::panels::bookmarks(app, ui, actions),
                        Page::Downloads => super::panels::downloads(app, ui, actions),
                    }
                } else if let Some(err) = &app.webview_error {
                    ui.add_space(70.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No se pudo iniciar el motor de páginas web")
                                .font(bold_font(24.0))
                                .color(pal().accent),
                        );
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(
                                "Chrust necesita Microsoft Edge WebView2 Runtime (incluido en Windows 10/11 actualizados).",
                            )
                            .color(pal().text)
                            .size(15.0),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "Instálalo desde: https://developer.microsoft.com/microsoft-edge/webview2/",
                            )
                            .color(pal().accent)
                            .size(14.0),
                        );
                        ui.add_space(18.0);
                        ui.label(
                            RichText::new(format!("Detalle técnico: {err}"))
                                .monospace()
                                .color(pal().muted)
                                .size(12.5),
                        );
                    });
                } else if app.webview().is_none() {
                    ui.centered_and_justified(|ui| {
                        ui.spinner();
                    });
                }
            });

    // Sobre una web no se puede pintar; sobre las páginas propias, sí.
    let covered = app.page.is_none() && app.webview().is_some();
    let bottom = if covered { content_rect.top() } else { f32::INFINITY };
    super::widgets::set_chrome_bottom(ctx, bottom);
    content_rect
}

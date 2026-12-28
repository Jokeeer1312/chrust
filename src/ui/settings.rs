//! Página de ajustes (chrust://ajustes). Se pinta con egui, así ninguna web
//! puede tocar las preferencias.

use super::Actions;
use crate::app::ChrustApp;
use crate::settings::SearchEngine;
use crate::style::*;
use eframe::egui::{self, RichText, Rounding};

pub(crate) fn show(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let mut settings = app.settings.clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(36.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(620.0);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(RichText::new("Ajustes").font(bold_font(28.0)).color(TEXT));
                    ui.add_space(18.0);

                    section(ui, "Buscador", |ui| {
                        for engine in SearchEngine::ALL {
                            ui.radio_value(&mut settings.search_engine, engine, engine.name());
                        }
                    });

                    section(ui, "Página de inicio", |ui| {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut app.home_draft)
                                .hint_text("Vacío: la página de inicio de Chrust")
                                .desired_width(f32::INFINITY),
                        );
                        // Se guarda al pulsar Enter o al salir del campo.
                        if response.lost_focus() {
                            settings.home_page = app.home_draft.trim().to_string();
                        }
                    });

                    section(ui, "Protección", |ui| {
                        ui.checkbox(
                            &mut settings.shield_enabled,
                            "Chrust Shield: bloquear anuncios y rechazar cookies",
                        );
                    });

                    if let Some(err) = &app.settings_error {
                        ui.label(RichText::new(err).color(ACCENT_SOFT));
                    }
                });
            });
        });

    if settings != app.settings {
        actions.new_settings = Some(settings);
    }
}

fn section(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(PANEL_BG)
        .rounding(Rounding::same(12.0))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).font(semibold_font(15.0)).color(TEXT));
            ui.add_space(6.0);
            content(ui);
        });
    ui.add_space(12.0);
}

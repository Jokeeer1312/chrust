//! Página de ajustes (chrust://ajustes). Se pinta con egui, así ninguna web
//! puede tocar las preferencias.

use super::Actions;
use crate::app::ChrustApp;
use crate::settings::{Appearance, SearchEngine};
use crate::VERSION;
use crate::style::*;
use crate::system;
use eframe::egui::{self, RichText, Rounding};

const RANGES: [(Option<u64>, &str); 4] = [
    (Some(3600), "Última hora"),
    (Some(86_400), "Últimas 24 horas"),
    (Some(604_800), "Últimos 7 días"),
    (None, "Todo"),
];

pub(crate) fn show(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let mut settings = app.settings.clone();
    super::panels::frame(ui, "Ajustes", |ui| {
        section(ui, "Apariencia", |ui| {
            ui.horizontal(|ui| {
                for appearance in Appearance::ALL {
                    ui.radio_value(&mut settings.appearance, appearance, appearance.name());
                }
            });
        });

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

        section(ui, "Descargas", |ui| {
            let folder = if settings.download_folder.is_empty() {
                "La carpeta Descargas del usuario"
            } else {
                &settings.download_folder
            };
            ui.label(RichText::new(folder).color(pal().muted));
            ui.horizontal(|ui| {
                let idle = app.folder_picker.is_none();
                let pick = egui::Button::new("Elegir carpeta…");
                if ui.add_enabled(idle, pick).clicked() {
                    let owner = app.factory.parent.get();
                    app.folder_picker = Some(system::pick_folder(owner));
                }
                if !settings.download_folder.is_empty()
                    && ui.button("Usar la predeterminada").clicked()
                {
                    settings.download_folder.clear();
                }
            });
        });

        section(ui, "Contraseñas y autorrelleno", |ui| {
            ui.checkbox(&mut settings.save_passwords, "Ofrecer guardar contraseñas");
            ui.checkbox(&mut settings.autofill, "Autorrellenar formularios");
            ui.label(
                RichText::new(
                    "Las guarda WebView2 en este equipo. Se borran desde el apartado de abajo.",
                )
                .size(12.0)
                .color(pal().muted),
            );
        });

        section(ui, "Protección", |ui| {
            ui.checkbox(
                &mut settings.shield_enabled,
                "Chrust Shield: bloquear anuncios y rechazar cookies",
            );
            let stats = app.shield.rules.stats;
            ui.label(
                RichText::new(format!(
                    "{} reglas de red · {} filtros cosméticos",
                    stats.network_rules, stats.cosmetic_rules
                ))
                .size(12.0)
                .color(pal().muted),
            );
            ui.add_space(6.0);
            if settings.shield_exceptions.is_empty() {
                ui.label(
                    RichText::new("Para desactivarlo en un sitio, pulse el escudo estando en él.")
                        .size(12.0)
                        .color(pal().muted),
                );
                return;
            }
            ui.label("Desactivado en:");
            let mut remove = None;
            for (index, site) in settings.shield_exceptions.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button("Quitar").clicked() {
                        remove = Some(index);
                    }
                    ui.label(site);
                });
            }
            if let Some(index) = remove {
                settings.shield_exceptions.remove(index);
            }
        });

        section(ui, "Borrar datos de navegación", |ui| clear_data(app, ui));

        ui.label(
            RichText::new(format!("Chrust {VERSION}"))
                .size(12.0)
                .color(pal().muted),
        );
        if let Some(err) = &app.settings_error {
            ui.label(RichText::new(err).color(pal().accent));
        }
    });

    if settings != app.settings {
        actions.new_settings = Some(settings);
    }
}

fn clear_data(app: &mut ChrustApp, ui: &mut egui::Ui) {
    let before = format!("{:?}", app.clear_options);
    let options = &mut app.clear_options;
    ui.horizontal(|ui| {
        for (range, name) in RANGES {
            ui.radio_value(&mut options.range, range, name);
        }
    });
    ui.checkbox(&mut options.history, "Historial");
    ui.checkbox(
        &mut options.cookies,
        "Cookies y datos de sitios (cierra las sesiones)",
    );
    ui.checkbox(&mut options.cache, "Caché");
    ui.checkbox(&mut options.downloads, "Lista de descargas (no los ficheros)");
    ui.checkbox(&mut options.passwords, "Contraseñas guardadas");
    ui.checkbox(&mut options.autofill, "Datos de autorrelleno");
    ui.add_space(6.0);

    // Cambiar lo elegido obliga a confirmar de nuevo.
    if before != format!("{:?}", app.clear_options) {
        app.clear_confirm = false;
    }
    if app.clear_confirm {
        ui.horizontal(|ui| {
            ui.label(RichText::new("No se puede deshacer.").color(pal().accent));
            if ui.button("Sí, borrar").clicked() {
                app.clear_confirm = false;
                app.clear_browsing_data(app.clear_options);
            }
            if ui.button("Cancelar").clicked() {
                app.clear_confirm = false;
            }
        });
    } else if ui
        .add_enabled(app.clear_options.any(), egui::Button::new("Borrar datos…"))
        .clicked()
    {
        app.clear_confirm = true;
        app.clear_status = None;
    }
    if let Some(status) = &app.clear_status {
        ui.label(status);
    }
}

fn section(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(pal().top)
        .rounding(Rounding::same(12.0))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).font(semibold_font(15.0)).color(pal().text));
            ui.add_space(6.0);
            content(ui);
        });
    ui.add_space(12.0);
}

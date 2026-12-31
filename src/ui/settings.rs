//! Página de ajustes (chrust://ajustes). Se pinta con egui, así ninguna web
//! puede tocar las preferencias.

use super::page::{
    card, check_row, control_row, divider, frame, heading, list_row, nav_item, radio_row,
    switch_row,
};
use super::widgets::{button, paint_favicon, paint_texture, segmented, text_field, text_line, Kind};
use super::Actions;
use crate::app::ChrustApp;
use crate::profile::ClearOptions;
use crate::settings::{Appearance, SearchEngine, Settings, UiFont};
use crate::style::*;
use crate::updates::Status;
use crate::system;
use crate::VERSION;
use eframe::egui::{
    self, Align, Color32, FontId, Layout, Margin, Order, Rect, RichText, Rounding, Sense, Stroke,
};
use std::cell::Cell;

/// Los apartados de la izquierda.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Section {
    #[default]
    Appearance,
    Start,
    Shield,
    Autofill,
    Downloads,
    Clear,
    About,
}

impl Section {
    const ALL: [(Self, &'static str, &'static str); 7] = [
        (Self::Appearance, ICON_COLOR, "Apariencia"),
        (Self::Start, ICON_SEARCH, "Buscador e inicio"),
        (Self::Shield, ICON_LOCK, "Chrust Shield"),
        (Self::Autofill, ICON_KEY, "Contraseñas y formularios"),
        (Self::Downloads, ICON_DOWNLOAD, "Descargas"),
        (Self::Clear, ICON_DELETE, "Borrar datos"),
        (Self::About, ICON_INFO, "Acerca de Chrust"),
    ];
}

const RANGES: [(Option<u64>, &str); 4] = [
    (Some(3600), "Última hora"),
    (Some(86_400), "24 horas"),
    (Some(604_800), "7 días"),
    (None, "Todo"),
];

pub(crate) fn show(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let mut settings = app.settings.clone();
    let area = ui.max_rect();
    let current = app.section;
    let chosen = Cell::new(current);
    let nav = |ui: &mut egui::Ui| {
        for (section, icon, label) in Section::ALL {
            if nav_item(ui, icon, label, section == current) {
                chosen.set(section);
            }
        }
    };
    frame(ui, "Ajustes", nav, |ui| {
        match current {
            Section::Appearance => appearance(ui, &mut settings),
            Section::Start => start(app, ui, &mut settings),
            Section::Shield => shield(app, ui, &mut settings),
            Section::Autofill => autofill(app, ui, &mut settings, &chosen),
            Section::Downloads => downloads(app, ui, &mut settings),
            Section::Clear => clear_data(app, ui),
            Section::About => about(app, ui, actions),
        }
        if let Some(err) = &app.settings_error {
            ui.label(RichText::new(err).color(pal().accent));
        }
    });
    if chosen.get() != current {
        app.section = chosen.get();
        app.clear_status = None;
    }
    if app.clear_confirm {
        confirm_clear(app, ui.ctx(), area);
    }
    if settings != app.settings {
        actions.new_settings = Some(settings);
    }
}

fn appearance(ui: &mut egui::Ui, settings: &mut Settings) {
    heading(ui, "Apariencia", "");
    card(ui, |ui| {
        control_row(ui, "Tema", "También lo siguen las webs que lo admiten.", 290.0, |ui| {
            let options = Appearance::ALL.map(|option| (option, option.name()));
            segmented(ui, &mut settings.appearance, options);
        });
        divider(ui);
        control_row(
            ui,
            "Fuente de Chrust",
            "Cambia la interfaz, no las páginas web.",
            190.0,
            |ui| {
                egui::ComboBox::from_id_salt("ui_font")
                    .selected_text(settings.ui_font.name())
                    .show_ui(ui, |ui| {
                        for font in UiFont::ALL {
                            ui.selectable_value(&mut settings.ui_font, font, font.name());
                        }
                    });
            },
        );
        divider(ui);
        control_row(
            ui,
            "Escala de la interfaz",
            "Ajusta el tamaño de menús, pestañas y controles.",
            210.0,
            |ui| {
                egui::ComboBox::from_id_salt("interface_scale")
                    .selected_text(format!("{}%", settings.interface_scale))
                    .show_ui(ui, |ui| {
                        for scale in [80, 90, 100, 110, 120, 130, 140] {
                            ui.selectable_value(
                                &mut settings.interface_scale,
                                scale,
                                format!("{scale}%"),
                            );
                        }
                    });
            },
        );
        divider(ui);
        switch_row(
            ui,
            "Barra de marcadores",
            "Debajo de la barra de direcciones. También con Ctrl+Mayús+B.",
            &mut settings.bookmarks_bar,
        );
    });
}

fn start(app: &mut ChrustApp, ui: &mut egui::Ui, settings: &mut Settings) {
    heading(
        ui,
        "Buscador",
        "El que se usa al escribir en la barra de direcciones y en la página de inicio.",
    );
    card(ui, |ui| {
        for (index, engine) in SearchEngine::ALL.into_iter().enumerate() {
            if index > 0 {
                divider(ui);
            }
            if radio_row(ui, engine.name(), "", settings.search_engine == engine) {
                settings.search_engine = engine;
            }
        }
    });

    heading(ui, "Página de inicio", "Es también la que se abre en las pestañas nuevas.");
    card(ui, |ui| {
        if radio_row(
            ui,
            "La de Chrust",
            "Con el buscador y tus accesos.",
            !app.home_custom,
        ) {
            app.home_custom = false;
            app.home_draft.clear();
            settings.home_page.clear();
        }
        divider(ui);
        if radio_row(ui, "Una dirección concreta", "", app.home_custom) {
            app.home_custom = true;
        }
        if app.home_custom {
            egui::Frame::none()
                .inner_margin(Margin {
                    left: 50.0,
                    right: 18.0,
                    top: 0.0,
                    bottom: 14.0,
                })
                .show(ui, |ui| {
                    let width = ui.available_width();
                    let response =
                        text_field(ui, &mut app.home_draft, "https://ejemplo.es", None, width);
                    // Se guarda al pulsar Enter o al salir del campo.
                    if response.lost_focus() {
                        settings.home_page = app.home_draft.trim().to_string();
                        app.home_custom = !settings.home_page.is_empty();
                    }
                });
        }
    });

    heading(ui, "Accesos", "Salen en la página de inicio de Chrust.");
    card(ui, |ui| {
        switch_row(
            ui,
            "Mostrar los sitios que más visitas",
            "Se calculan en este equipo con tu historial y tus marcadores.",
            &mut settings.start_tiles,
        );
        if settings.hidden_tiles.is_empty() {
            return;
        }
        divider(ui);
        control_row(
            ui,
            "Accesos quitados",
            "No vuelven a salir hasta que los recuperes.",
            160.0,
            |ui| {
                if button(ui, "Recuperar todos", Kind::Plain, true) {
                    settings.hidden_tiles.clear();
                }
            },
        );
        let recover = (ICON_UNDO, "Recuperar");
        site_list(app, ui, "acceso", &mut settings.hidden_tiles, recover);
    });
}

/// Lista de sitios con un botón que los saca de ella.
fn site_list(
    app: &ChrustApp,
    ui: &mut egui::Ui,
    id: &str,
    sites: &mut Vec<String>,
    action: (&'static str, &str),
) {
    let mut remove = None;
    for (index, site) in sites.iter().enumerate() {
        let (_, pressed) = list_row(ui, (id, index), 42.0, &[action], |ui, area| {
            let center = area.left_center() + egui::vec2(8.0, 0.0);
            let icon = Rect::from_center_size(center, egui::vec2(16.0, 16.0));
            paint_favicon(ui, &app.icons, &format!("https://{site}"), icon);
            let left = area.left_center() + egui::vec2(28.0, 0.0);
            let font = FontId::proportional(14.0);
            text_line(ui, left, site, font, pal().text, area.width() - 28.0);
        });
        if pressed.is_some() {
            remove = Some(index);
        }
    }
    if let Some(index) = remove {
        sites.remove(index);
    }
    ui.add_space(6.0);
}

fn shield(app: &ChrustApp, ui: &mut egui::Ui, settings: &mut Settings) {
    heading(ui, "Chrust Shield", "");
    card(ui, |ui| {
        switch_row(
            ui,
            "Bloquear anuncios y rastreadores",
            "",
            &mut settings.shield_enabled,
        );
        divider(ui);
        switch_row(
            ui,
            "Rechazar avisos de cookies",
            "Pulsa «Rechazar» por ti. Solo actúa con el bloqueador encendido.",
            &mut settings.reject_cookies,
        );
        divider(ui);
        let detail = format!(
            "{} peticiones bloqueadas y {} avisos de cookies rechazados.",
            app.blocked_count, app.cookies_rejected
        );
        control_row(ui, "Desde que se abrió Chrust", &detail, 0.0, |_| {});
        divider(ui);
        let stats = app.shield.rules.stats;
        let detail = format!(
            "{} reglas de red y {} filtros cosméticos.",
            stats.network_rules, stats.cosmetic_rules
        );
        control_row(ui, "Lista de filtros", &detail, 0.0, |_| {});
    });

    heading(
        ui,
        "Sitios en los que está apagado",
        "Para añadir uno, pulsa el escudo de la barra estando en esa web.",
    );
    card(ui, |ui| {
        if settings.shield_exceptions.is_empty() {
            control_row(ui, "Ninguno", "", 0.0, |_| {});
            return;
        }
        ui.add_space(6.0);
        let action = (ICON_STOP, "Volver a encenderlo aquí");
        site_list(app, ui, "sitio", &mut settings.shield_exceptions, action);
    });
}

fn autofill(app: &mut ChrustApp, ui: &mut egui::Ui, settings: &mut Settings, go: &Cell<Section>) {
    heading(
        ui,
        "Contraseñas y formularios",
        "Lo guarda WebView2, el motor de Windows, en este equipo. Chrust no lo ve.",
    );
    card(ui, |ui| {
        switch_row(
            ui,
            "Ofrecer guardar contraseñas",
            "Al iniciar sesión en una web.",
            &mut settings.save_passwords,
        );
        divider(ui);
        switch_row(
            ui,
            "Rellenar formularios",
            "Nombre, dirección, correo y otros datos que ya hayas escrito.",
            &mut settings.autofill,
        );
        divider(ui);
        control_row(ui, "Borrar lo guardado", "", 130.0, |ui| {
            if button(ui, "Elegir…", Kind::Plain, true) {
                app.clear_options = ClearOptions {
                    history: false,
                    cookies: false,
                    cache: false,
                    downloads: false,
                    passwords: true,
                    autofill: true,
                    range: None,
                };
                go.set(Section::Clear);
            }
        });
    });
}

fn downloads(app: &mut ChrustApp, ui: &mut egui::Ui, settings: &mut Settings) {
    heading(ui, "Descargas", "");
    card(ui, |ui| {
        let folder = if settings.download_folder.is_empty() {
            "Descargas, la carpeta de Windows"
        } else {
            &settings.download_folder
        }
        .to_string();
        control_row(ui, "Guardar en", &folder, 120.0, |ui| {
            let idle = app.folder_picker.is_none();
            if button(ui, "Cambiar", Kind::Plain, idle) {
                let owner = app.factory.parent.get();
                app.folder_picker = Some(system::pick_folder(owner));
            }
        });
        if !settings.download_folder.is_empty() {
            divider(ui);
            control_row(ui, "Volver a la carpeta de Windows", "", 140.0, |ui| {
                if button(ui, "Restablecer", Kind::Plain, true) {
                    settings.download_folder.clear();
                }
            });
        }
    });
}

fn about(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    heading(ui, "Acerca de Chrust", "");
    card(ui, |ui| {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 88.0), Sense::hover());
        let center = rect.left_center() + egui::vec2(46.0, 0.0);
        if let Some(logo) = app.icons.logo(ui.ctx()) {
            let square = Rect::from_center_size(center, egui::vec2(52.0, 52.0));
            paint_texture(ui, &logo, square);
        }
        let left = center + egui::vec2(44.0, -10.0);
        text_line(ui, left, "Chrust", semibold_font(18.0), pal().text, 300.0);
        text_line(
            ui,
            left + egui::vec2(0.0, 22.0),
            &format!("Versión {VERSION}"),
            FontId::proportional(13.0),
            pal().muted,
            300.0,
        );
        divider(ui);
        let engine = match &app.engine_version {
            Some(version) => format!("Microsoft WebView2 {version}"),
            None => "Microsoft WebView2".to_string(),
        };
        control_row(ui, "Motor de páginas", &engine, 0.0, |_| {});
        divider(ui);
        update_row(app, ui, actions);
    });
}

fn update_row(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let detail = match &app.updates.status {
        Status::Idle => "Se buscan al abrir Chrust.".to_string(),
        Status::Checking => "Buscando…".to_string(),
        Status::UpToDate => "Tienes la última versión.".to_string(),
        Status::Downloading(version) => format!("Descargando la {version}…"),
        Status::Ready(info) => {
            format!("La {} está lista.", info.TargetFullRelease.Version)
        }
        Status::NotInstalled => {
            "Esta copia no está instalada: usa el instalador de GitHub.".to_string()
        }
        Status::Failed(err) => format!("No se pudo actualizar: {err}"),
    };
    let ready = matches!(app.updates.status, Status::Ready(_));
    control_row(ui, "Actualizaciones", &detail, 160.0, |ui| {
        if ready {
            actions.restart_to_update |= button(ui, "Reiniciar", Kind::Primary, true);
        } else {
            let idle = !app.updates.busy();
            actions.check_updates |= button(ui, "Buscar ahora", Kind::Plain, idle);
        }
    });
}

// ---------- Borrar datos ----------

/// Lo elegido, en palabras: para la confirmación.
fn chosen_data(options: &ClearOptions) -> Vec<&'static str> {
    [
        (options.history, "historial"),
        (options.cookies, "cookies y datos de sitios"),
        (options.cache, "caché"),
        (options.downloads, "lista de descargas"),
        (options.passwords, "contraseñas guardadas"),
        (options.autofill, "datos de formularios"),
    ]
    .into_iter()
    .filter_map(|(wanted, name)| wanted.then_some(name))
    .collect()
}

fn clear_data(app: &mut ChrustApp, ui: &mut egui::Ui) {
    heading(ui, "Borrar datos de navegación", "Elige qué borrar y desde cuándo.");
    let options = &mut app.clear_options;
    card(ui, |ui| {
        control_row(ui, "Desde", "", 360.0, |ui| {
            segmented(ui, &mut options.range, RANGES);
        });
    });
    card(ui, |ui| {
        for (index, (title, detail, on)) in [
            ("Historial", "Las páginas visitadas.", &mut options.history),
            (
                "Cookies y datos de sitios",
                "Se cerrará la sesión en la mayoría de las webs.",
                &mut options.cookies,
            ),
            (
                "Caché",
                "Imágenes y ficheros guardados para cargar antes.",
                &mut options.cache,
            ),
            (
                "Lista de descargas",
                "Los ficheros descargados no se borran.",
                &mut options.downloads,
            ),
            (
                "Contraseñas guardadas",
                "No se podrán recuperar.",
                &mut options.passwords,
            ),
            (
                "Datos de formularios",
                "Lo que se rellena solo.",
                &mut options.autofill,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if index > 0 {
                divider(ui);
            }
            check_row(ui, title, detail, on);
        }
    });
    ui.horizontal(|ui| {
        if button(ui, "Borrar datos", Kind::Primary, app.clear_options.any()) {
            app.clear_confirm = true;
            app.clear_status = None;
        }
        if let Some(status) = &app.clear_status {
            ui.add_space(8.0);
            ui.label(RichText::new(status).size(13.0).color(pal().muted));
        }
    });
}

/// La confirmación, en el centro y con lo demás atenuado. Aquí no hay web
/// debajo, así que nada la tapa.
fn confirm_clear(app: &mut ChrustApp, ctx: &egui::Context, area: Rect) {
    let shade = egui::Area::new("sombra".into())
        .order(Order::Middle)
        .fixed_pos(area.min)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(area.size(), Sense::click());
            let color = Color32::from_black_alpha(110);
            ui.painter().rect_filled(rect, Rounding::ZERO, color);
            response
        });
    let mut cancel = shade.inner.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut accept = false;
    let size = egui::vec2(420.0, 190.0);
    egui::Area::new("confirmar_borrado".into())
        .order(Order::Foreground)
        .fixed_pos(area.center() - size / 2.0)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(pal().card)
                .stroke(Stroke::new(1.0_f32, pal().border))
                .rounding(Rounding::same(16.0))
                .inner_margin(Margin::same(24.0))
                .show(ui, |ui| {
                    ui.set_width(size.x - 48.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let title = RichText::new("¿Borrar estos datos?").font(semibold_font(18.0));
                    ui.label(title.color(pal().text));
                    ui.add_space(10.0);
                    let since = match app.clear_options.range {
                        Some(3600) => "de la última hora",
                        Some(86_400) => "de las últimas 24 horas",
                        Some(_) => "de los últimos 7 días",
                        None => "desde siempre",
                    };
                    let what = chosen_data(&app.clear_options).join(", ");
                    let text = format!("Se borrará, {since}: {what}. No se puede deshacer.");
                    ui.label(RichText::new(text).size(13.5).color(pal().muted));
                    ui.add_space(22.0);
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        accept = button(ui, "Borrar", Kind::Primary, true);
                        cancel |= button(ui, "Cancelar", Kind::Plain, true);
                    });
                });
        });
    if accept {
        app.clear_browsing_data(app.clear_options);
    }
    if accept || cancel {
        app.clear_confirm = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_confirmacion_dice_lo_elegido() {
        let options = ClearOptions::default();
        assert_eq!(
            chosen_data(&options),
            ["historial", "cookies y datos de sitios", "caché"]
        );
    }
}

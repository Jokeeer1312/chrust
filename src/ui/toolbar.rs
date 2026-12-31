//! Barra de navegación y de direcciones.

use super::column::Column;
use super::widgets::{hint, icon_button, icon_text, paint_arc, paint_shield, paint_texture};
use super::Actions;
use crate::app::ChrustApp;
use crate::data::DownloadState;
use crate::pages_internal::Page;
use crate::style::*;
use crate::urls::is_web_url;
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontId, Layout, Margin, RichText, Rounding, Sense,
    Stroke, WidgetInfo, WidgetType,
};
use std::f32::consts::{FRAC_PI_2, TAU};

const FIELD_HEIGHT: f32 = 34.0;
const BUTTON: f32 = 34.0;

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    // El estado de los botones se pregunta al motor en cada fotograma.
    let (can_go_back, can_go_forward) = match app.webview() {
        Some(webview) => (
            webview.can_go_back().unwrap_or(false),
            webview.can_go_forward().unwrap_or(false),
        ),
        None => (false, false),
    };
    let can_go_back = can_go_back || app.page.is_some();
    let can_go_forward = can_go_forward && app.page.is_none();

    let toolbar = egui::TopBottomPanel::top("toolbar")
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(pal().top).inner_margin(Margin {
            left: 10.0,
            right: 10.0,
            top: 5.0,
            bottom: 6.0,
        }))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let back = icon_button(ui, ICON_BACK, FALLBACK_BACK, "Atrás", can_go_back, false);
                actions.go_back = can_go_back && back.clicked();
                let forward = icon_button(
                    ui,
                    ICON_FORWARD,
                    FALLBACK_FORWARD,
                    "Adelante",
                    can_go_forward,
                    false,
                );
                actions.go_forward = can_go_forward && forward.clicked();
                if app.loading() {
                    let stop = icon_button(ui, ICON_STOP, "×", "Detener", true, false);
                    actions.stop = stop.clicked();
                } else {
                    let web = app.page.is_none();
                    let reload =
                        icon_button(ui, ICON_REFRESH, FALLBACK_REFRESH, "Recargar", web, false);
                    actions.reload = web && reload.clicked();
                }
                ui.add_space(6.0);

                // A la derecha: escudo, descargas (si las hay) y el menú.
                let downloads = !app.downloads.list.is_empty();
                let buttons = if downloads { 3.0 } else { 2.0 };
                let width = ui.available_width() - buttons * (BUTTON + 2.0) - 6.0;
                address_bar(app, ui, actions, width.max(180.0));
                ui.add_space(6.0);

                shield_button(app, ui, actions);
                if downloads {
                    downloads_button(app, ui, actions);
                }
                let open = app.column == Some(Column::Menu);
                if icon_button(ui, ICON_MORE, FALLBACK_MORE, "Menú", true, open).clicked() {
                    actions.toggle_column = Some(Column::Menu);
                }
            });
        });

    if !app.settings.bookmarks_bar && !app.suggestions_open() {
        let rect = toolbar.response.rect;
        ctx.layer_painter(egui::LayerId::background()).hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0_f32, pal().border),
        );
    }
}

fn address_bar(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions, width: f32) {
    let (rect, area) = ui.allocate_exact_size(egui::vec2(width, FIELD_HEIGHT), Sense::hover());
    app.address_rect = rect;
    let had_focus = app
        .address_id
        .is_some_and(|id| ui.memory(|memory| memory.has_focus(id)));
    // El borde por fuera, que no tape las letras.
    let (fill, stroke) = if had_focus {
        (pal().card, Stroke::new(2.0_f32, pal().accent))
    } else if area.hovered() {
        (pal().hover, Stroke::NONE)
    } else {
        (pal().field, Stroke::NONE)
    };
    ui.painter()
        .rect(rect, Rounding::same(FIELD_HEIGHT / 2.0), fill, stroke);

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(12.0, 4.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 8.0;
    site_mark(app, &mut child);

    app.move_in_suggestions(child.ctx());
    let zoom_badge = if !app.address_dirty && child.available_width() >= 210.0 {
        app.zoom_badge()
    } else {
        None
    };
    let zoom_width = if zoom_badge.is_some() { 50.0 } else { 0.0 };
    let edit_width = (child.available_width() - 34.0 - zoom_width).max(80.0);
    let plain = had_focus || app.address_dirty;
    let mut layouter = |ui: &egui::Ui, text: &str, _wrap: f32| {
        ui.fonts(|fonts| fonts.layout_job(address_job(text, plain)))
    };
    let response = child.add_sized(
        [edit_width, 24.0],
        egui::TextEdit::singleline(&mut app.address)
            .font(FontId::proportional(14.0))
            .vertical_align(Align::Center)
            .hint_text(
                RichText::new(format!(
                    "Busca en {} o escribe una dirección",
                    app.settings.search_engine.name()
                ))
                .color(pal().muted),
            )
            .layouter(&mut layouter)
            .frame(false),
    );

    app.address_id = Some(response.id);
    if response.changed() {
        app.address_dirty = true;
        app.update_suggestions();
    }
    let focused = response.has_focus();
    // Como en cualquier navegador, al entrar en la barra se selecciona todo
    // (al soltar el ratón, que si no lo deshace).
    if response.gained_focus() {
        app.select_address = true;
    }
    if app.select_address && focused && !child.input(|i| i.pointer.any_down()) {
        if let Some(mut state) = egui::TextEdit::load_state(child.ctx(), response.id) {
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(app.address.chars().count()),
            )));
            state.store(child.ctx(), response.id);
        }
        app.select_address = false;
    }
    let left = response.lost_focus();
    let enter = left && child.input(|i| i.key_pressed(egui::Key::Enter));
    let escape = left && child.input(|i| i.key_pressed(egui::Key::Escape));

    if app.current_site().is_some() && !app.address_dirty {
        star_button(app, &mut child, actions);
    }
    if let Some(percent) = zoom_badge {
        let (badge, _) =
            child.allocate_exact_size(egui::vec2(42.0, 24.0), Sense::hover());
        child
            .painter()
            .rect_filled(badge, Rounding::same(12.0), pal().accent.gamma_multiply(0.22));
        child.painter().text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            format!("{percent}%"),
            FontId::proportional(11.5),
            pal().accent,
        );
    }

    if enter {
        let target = match app.selected() {
            Some(suggestion) => suggestion.url.clone(),
            None => app.address.trim().to_string(),
        };
        app.address_dirty = false;
        actions.navigate_to = Some(target);
    } else if app.address_dirty && !focused {
        // Clic fuera sin navegar: se restaura la dirección. Sobre las
        // sugerencias no, o desaparecerían antes del clic.
        let on_list = !escape
            && child.input(|i| {
                i.pointer
                    .interact_pos()
                    .is_some_and(|pos| app.suggestions_rect.contains(pos))
            });
        if !on_list {
            app.address_dirty = false;
            app.address = app.address_text();
            app.close_suggestions();
        }
    }
}

/// Qué hay en la dirección: página de Chrust, conexión segura o no.
fn site_mark(app: &ChrustApp, ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
    let url = app.display_url();
    if app.address_dirty {
        icon_text(ui, rect.center(), ICON_SEARCH, 13.0, pal().muted);
    } else if url.starts_with("https://") {
        icon_text(ui, rect.center(), ICON_LOCK, 13.0, pal().muted);
        hint(response, "Conexión segura");
    } else if is_web_url(url) {
        icon_text(ui, rect.center(), ICON_WARNING, 14.0, pal().accent);
        hint(response, "Conexión no segura: lo que escribas podría verse");
        ui.label(RichText::new("No seguro").size(12.5).color(pal().accent));
    } else if let Some(logo) = app.icons.logo(ui.ctx()) {
        paint_texture(ui, &logo, rect);
    }
}

/// La dirección con el sitio destacado y el resto en gris. Mientras se
/// escribe, toda igual.
fn address_job(text: &str, plain: bool) -> LayoutJob {
    let format = |color: Color32| TextFormat::simple(FontId::proportional(14.0), color);
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let start = match text.find("://") {
        Some(at) if !plain && is_web_url(text) => at + 3,
        _ => {
            job.append(text, 0.0, format(pal().text));
            return job;
        }
    };
    let end = text[start..]
        .find(['/', '?', '#'])
        .map_or(text.len(), |at| start + at);
    for (part, color) in [
        (&text[..start], pal().muted),
        (&text[start..end], pal().text),
        (&text[end..], pal().muted),
    ] {
        job.append(part, 0.0, format(color));
    }
    job
}

/// La estrella: añade el marcador y, si ya lo es, abre su edición.
fn star_button(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), Sense::click());
    let url = app.display_url();
    let position = app.bookmarks.list.iter().position(|mark| mark.url == url);
    if response.hovered() {
        ui.painter()
            .circle_filled(rect.center(), 13.0, pal().border);
    }
    let (icon, color, tooltip) = match position {
        Some(_) => (ICON_STAR_FULL, pal().accent, "Editar marcador"),
        None => (ICON_STAR, pal().text, "Añadir a marcadores (Ctrl+D)"),
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tooltip));
    icon_text(ui, rect.center(), icon, 14.0, color);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if hint(response, tooltip).clicked() {
        match position {
            Some(index) => actions.toggle_column = Some(Column::Bookmark(index)),
            None => actions.toggle_bookmark = true,
        }
    }
}

/// El escudo, encendido o apagado para la página que se ve.
fn shield_button(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let excepted = app.site_excepted();
    let on = app.shield_enabled && !excepted;
    let tooltip = match (app.shield_enabled, excepted) {
        (false, _) => "Escudo apagado",
        (true, true) => "Escudo apagado en este sitio",
        (true, false) => "Escudo encendido",
    };
    let open = app.column == Some(Column::Shield);
    let response = icon_button(ui, "", "", tooltip, true, open);
    paint_shield(ui.painter(), response.rect.center(), 17.0, on);
    if response.clicked() {
        actions.toggle_column = Some(Column::Shield);
    }
}

/// Descargas, con un anillo que enseña el avance de las que están en curso.
fn downloads_button(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    let open = app.page == Some(Page::Downloads);
    let response = icon_button(
        ui,
        ICON_DOWNLOAD,
        FALLBACK_DOWNLOAD,
        "Descargas (Ctrl+J)",
        true,
        open,
    );
    let running = app
        .downloads
        .list
        .iter()
        .filter(|item| item.state == DownloadState::Running);
    let (mut any, mut received, mut total) = (false, 0i64, 0i64);
    for item in running {
        any = true;
        if item.total > 0 {
            received += item.received;
            total += item.total;
        }
    }
    if any {
        let center = response.rect.center();
        let line = |color| Stroke::new(2.0_f32, color);
        paint_arc(ui, center, 14.5, 0.0, TAU, line(pal().border));
        let part = if total > 0 {
            (received as f32 / total as f32).clamp(0.03, 1.0)
        } else {
            0.25
        };
        paint_arc(ui, center, 14.5, -FRAC_PI_2, TAU * part, line(pal().accent));
    }
    if response.clicked() {
        actions.open_page = Some(Page::Downloads);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_destaca_el_sitio() {
        let parts = |text, plain| -> Vec<String> {
            let job = address_job(text, plain);
            job.sections
                .iter()
                .map(|part| job.text[part.byte_range.clone()].to_string())
                .collect()
        };
        assert_eq!(
            parts("https://ejemplo.es/ruta?a", false),
            ["https://", "ejemplo.es", "/ruta?a"]
        );
        assert_eq!(parts("https://ejemplo.es/a", true).len(), 1);
        assert_eq!(parts("chrust://ajustes", false).len(), 1);
        // Lo que se pinta tiene que ser lo mismo que se edita.
        assert_eq!(address_job("https://ñ.es", false).text, "https://ñ.es");
    }
}

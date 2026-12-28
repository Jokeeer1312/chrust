//! Barra de navegación y de direcciones.

use super::widgets::{nav_button, small_accent_button, star_button};
use super::Actions;
use crate::app::ChrustApp;
use crate::pages_internal::Page;
use crate::style::*;
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{
    self, Align, Color32, FontId, Layout, Margin, RichText, Rounding, Sense, Stroke,
};

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) -> egui::Rect {
    let is_https = app.display_url().starts_with("https://");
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

    // ---------- Fila 2: navegación + barra de direcciones ----------
    let toolbar_resp = egui::TopBottomPanel::top("toolbar")
        .frame(egui::Frame::none().fill(PANEL_BG).inner_margin(Margin {
            left: 12.0,
            right: 12.0,
            top: 4.0,
            bottom: 8.0,
        }))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                if nav_button(ui, ICON_BACK, FALLBACK_BACK, "Atrás", can_go_back) {
                    actions.go_back = true;
                }
                if nav_button(
                    ui,
                    ICON_FORWARD,
                    FALLBACK_FORWARD,
                    "Adelante",
                    can_go_forward,
                ) {
                    actions.go_forward = true;
                }
                if nav_button(
                    ui,
                    ICON_REFRESH,
                    FALLBACK_REFRESH,
                    "Recargar",
                    app.page.is_none(),
                ) {
                    actions.reload = true;
                }
                if nav_button(ui, ICON_HOME, FALLBACK_HOME, "Inicio", true) {
                    actions.go_home = true;
                }

                ui.add_space(4.0);

                // Barra de direcciones en forma de píldora
                // Se reserva el hueco del botón de ajustes.
                let field_w = (ui.available_width() - 4.0 * 38.0).max(180.0);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(field_w, 36.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, Rounding::same(13.0), ADDRESS_BG);

                let enter_pressed;
                let go_clicked;
                let address_focused;

                {
                    let inner = rect.shrink2(egui::vec2(12.0, 5.0));
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    child.spacing_mut().item_spacing.x = 7.0;

                    let lock_color = if is_https { GREEN } else { MUTED };
                    child.label(
                        RichText::new(icon_or(ICON_LOCK, FALLBACK_LOCK))
                            .font(icon_font_or(13.0))
                            .color(lock_color),
                    );

                    app.move_in_suggestions(child.ctx());
                    let edit_w = (child.available_width() - 80.0).max(80.0);
                    let response = child.add_sized(
                        [edit_w, 24.0],
                        egui::TextEdit::singleline(&mut app.address)
                            .font(FontId::proportional(15.0))
                            .text_color(TEXT)
                            .hint_text(
                                RichText::new(format!(
                                    "Busca en {} o escribe una dirección…",
                                    app.settings.search_engine.name()
                                ))
                                .color(MUTED.gamma_multiply(0.75)),
                            )
                            .frame(false),
                    );

                    app.address_id = Some(response.id);
                    if response.changed() {
                        app.address_dirty = true;
                        app.update_suggestions();
                    }
                    address_focused = response.has_focus();
                    // Como en cualquier navegador, al entrar en la barra se
                    // selecciona todo (al soltar el ratón, que si no lo deshace).
                    if response.gained_focus() {
                        app.select_address = true;
                    }
                    if app.select_address
                        && address_focused
                        && !child.input(|i| i.pointer.any_down())
                    {
                        if let Some(mut state) =
                            egui::TextEdit::load_state(child.ctx(), response.id)
                        {
                            state.cursor.set_char_range(Some(CCursorRange::two(
                                CCursor::new(0),
                                CCursor::new(app.address.chars().count()),
                            )));
                            state.store(child.ctx(), response.id);
                        }
                        app.select_address = false;
                    }
                    enter_pressed =
                        response.lost_focus() && child.input(|i| i.key_pressed(egui::Key::Enter));

                    let marked = app.bookmarks.contains(app.display_url());
                    if star_button(&mut child, marked, app.current_site().is_some()) {
                        actions.toggle_bookmark = true;
                    }
                    go_clicked = small_accent_button(&mut child, "Ir", 34.0, 26.0);

                    if enter_pressed || go_clicked {
                        let target = match app.selected() {
                            Some(suggestion) => suggestion.url.clone(),
                            None => app.address.trim().to_string(),
                        };
                        app.address_dirty = false;
                        actions.navigate_to = Some(target);
                    } else if app.address_dirty && !address_focused {
                        // Clic fuera sin navegar: se restaura la dirección. Sobre
                        // las sugerencias no, o desaparecerían antes del clic.
                        let on_list = child.input(|i| {
                            i.pointer
                                .interact_pos()
                                .is_some_and(|pos| app.suggestions_rect.contains(pos))
                        });
                        if !on_list {
                            app.address_dirty = false;
                            app.address = app.display_url().to_string();
                            app.close_suggestions();
                        }
                    }
                }

                for (page, icon, fallback) in [
                    (Page::Bookmarks, ICON_BOOKMARKS, FALLBACK_BOOKMARKS),
                    (Page::History, ICON_HISTORY, FALLBACK_HISTORY),
                    (Page::Downloads, ICON_DOWNLOAD, FALLBACK_DOWNLOAD),
                ] {
                    if nav_button(ui, icon, fallback, page.title(), true) {
                        actions.open_page = Some(page);
                    }
                }
                if nav_button(ui, ICON_SETTINGS, FALLBACK_SETTINGS, "Ajustes", true) {
                    actions.open_page = Some(Page::Settings);
                }

                // Borde de la píldora (y resplandor si tiene el foco)
                let painter = ui.painter();
                if address_focused {
                    painter.rect_stroke(
                        rect.expand(2.5),
                        Rounding::same(15.5),
                        Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 96, 128, 42)),
                    );
                }
                let stroke_color = if address_focused { ACCENT } else { BORDER };
                painter.rect_stroke(
                    rect,
                    Rounding::same(13.0),
                    Stroke::new(1.0_f32, stroke_color),
                );
            });
        });

    toolbar_resp.response.rect
}

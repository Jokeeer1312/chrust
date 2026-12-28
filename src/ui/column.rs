//! La columna de la derecha: el menú "⋯", el escudo, los marcadores que no
//! caben y las opciones de un marcador o de una pestaña. Es un panel y no un
//! menú desplegable porque el WebView2 es una ventana nativa y lo taparía.

use super::settings::Section;
use super::widgets::{
    button, icon_text, paint_favicon, paint_shield, paint_switch, page_icon, small_icon_at,
    text_field, text_line, Kind,
};
use super::Actions;
use crate::app::ChrustApp;
use crate::pages_internal::Page;
use crate::style::*;
use eframe::egui::{
    self, Align2, FontId, Margin, Rect, Response, RichText, Rounding, Sense, Stroke, WidgetInfo,
    WidgetType,
};

const WIDTH: f32 = 272.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Column {
    Menu,
    Shield,
    /// Los marcadores que no caben en la barra.
    MoreBookmarks,
    /// Editar el marcador de esa posición.
    Bookmark(usize),
    /// Opciones de una pestaña.
    Tab(u64),
}

pub(crate) fn show(app: &mut ChrustApp, ctx: &egui::Context, actions: &mut Actions) {
    // Lo que se señalaba puede haber desaparecido.
    match app.column {
        Some(Column::Bookmark(index)) if index >= app.bookmarks.list.len() => app.column = None,
        Some(Column::Tab(id)) if !app.tabs.list.iter().any(|tab| tab.id == id) => {
            app.column = None;
        }
        Some(Column::MoreBookmarks)
            if !app.settings.bookmarks_bar
                || app.first_hidden_bookmark >= app.bookmarks.list.len() =>
        {
            app.column = None;
        }
        _ => {}
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.column = None;
    }
    let Some(column) = app.column else {
        return;
    };
    egui::SidePanel::right("columna")
        .exact_width(WIDTH)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::none()
                .fill(pal().top)
                .inner_margin(Margin::symmetric(10.0, 10.0)),
        )
        .show(ctx, |ui| {
            let edge = ui.max_rect().expand(10.0);
            ui.painter().with_clip_rect(edge).vline(
                edge.left() + 0.5,
                edge.y_range(),
                Stroke::new(1.0_f32, pal().border),
            );
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical()
                .id_salt(format!("{column:?}"))
                .show(ui, |ui| match column {
                    Column::Menu => menu(app, ui, actions),
                    Column::Shield => shield(app, ui, actions),
                    Column::MoreBookmarks => more_bookmarks(app, ui, actions),
                    Column::Bookmark(index) => bookmark(app, ui, actions, index),
                    Column::Tab(id) => tab(app, ui, actions, id),
                });
        });
}

fn menu(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    actions.new_tab = item(ui, ICON_ADD, "Nueva pestaña", "Ctrl+T");
    actions.reopen_tab = item(ui, ICON_UNDO, "Reabrir pestaña cerrada", "Ctrl+Mayús+T");
    actions.go_home = item(ui, ICON_HOME, "Página de inicio", "");
    divider(ui);
    for (page, keys) in [
        (Page::History, "Ctrl+H"),
        (Page::Downloads, "Ctrl+J"),
        (Page::Bookmarks, "Ctrl+Mayús+O"),
    ] {
        if item(ui, page_icon(page), page.title(), keys) {
            actions.open_page = Some(page);
        }
    }
    let response = row(ui, ICON_BAR, "Barra de marcadores", "");
    let on = app.settings.bookmarks_bar;
    let center = response.rect.right_center() - egui::vec2(28.0, 0.0);
    paint_switch(ui, response.id, center, on);
    actions.toggle_bookmarks_bar = response.clicked();
    divider(ui);
    if item(ui, ICON_DELETE, "Borrar datos…", "Ctrl+Mayús+Supr") {
        actions.open_settings = Some(Section::Clear);
    }
    if item(ui, ICON_SETTINGS, "Ajustes", "") {
        actions.open_page = Some(Page::Settings);
    }
}

fn shield(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    heading(ui, "Chrust Shield", actions);
    let site = app.current_site();
    let excepted = app.site_excepted();
    let on = app.shield_enabled && !excepted;

    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 116.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(12.0), pal().field);
    paint_shield(ui.painter(), rect.center_top() + egui::vec2(0.0, 36.0), 34.0, on);
    let state = match (app.shield_enabled, excepted) {
        (false, _) => "Apagado en todas las webs",
        (true, true) => "Apagado en este sitio",
        (true, false) => "Encendido",
    };
    ui.painter().text(
        rect.center_top() + egui::vec2(0.0, 72.0),
        Align2::CENTER_CENTER,
        state,
        semibold_font(14.0),
        pal().text,
    );
    ui.painter().text(
        rect.center_top() + egui::vec2(0.0, 93.0),
        Align2::CENTER_CENTER,
        format!(
            "{} bloqueados · {} avisos de cookies",
            app.blocked_count, app.cookies_rejected
        ),
        FontId::proportional(12.0),
        pal().muted,
    );
    ui.add_space(10.0);

    if let Some(site) = site.filter(|_| app.shield_enabled) {
        if switch_item(ui, &format!("En {site}"), !excepted) {
            actions.toggle_site_shield = true;
        }
    }
    if switch_item(ui, "En todas las webs", app.shield_enabled) {
        actions.toggle_shield = true;
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new("Bloquea anuncios y rastreadores y rechaza los avisos de cookies. Al cambiarlo se recarga la página.")
            .size(12.0)
            .color(pal().muted),
    );
    divider(ui);
    if item(ui, ICON_SETTINGS, "Ajustes del escudo", "") {
        actions.open_settings = Some(Section::Shield);
    }
}

fn more_bookmarks(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    heading(ui, "Más marcadores", actions);
    let hidden = app.bookmarks.list.iter().enumerate();
    for (index, mark) in hidden.skip(app.first_hidden_bookmark) {
        let response = row_with(ui, &mark.title, "", |ui, rect| {
            paint_favicon(ui, &app.icons, &mark.url, rect);
        });
        if response.middle_clicked() {
            actions.open_behind = Some(mark.url.clone());
        } else if response.clicked() {
            actions.navigate_to = Some(mark.url.clone());
        } else if response.secondary_clicked() {
            actions.toggle_column = Some(Column::Bookmark(index));
        }
    }
    divider(ui);
    if item(ui, ICON_BOOKMARKS, "Todos los marcadores", "") {
        actions.open_page = Some(Page::Bookmarks);
    }
}

fn bookmark(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions, index: usize) {
    heading(ui, "Editar marcador", actions);
    let width = ui.available_width();
    let mut enter = false;
    for (label, hint, text) in [
        ("Nombre", "Solo el icono", &mut app.bookmark_draft.0),
        ("Dirección", "https://…", &mut app.bookmark_draft.1),
    ] {
        ui.add_space(6.0);
        ui.label(RichText::new(label).size(12.0).color(pal().muted));
        ui.add_space(2.0);
        let response = text_field(ui, text, hint, None, width);
        enter |= response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let valid = !app.bookmark_draft.1.trim().is_empty();
        let save = button(ui, "Guardar", Kind::Primary, valid);
        if (save || enter) && valid {
            app.save_bookmark_draft(index);
            actions.close_column = true;
        }
        if button(ui, "Cancelar", Kind::Plain, true) {
            actions.close_column = true;
        }
    });
    ui.add_space(6.0);
    divider(ui);
    let url = app.bookmarks.list[index].url.clone();
    if item(ui, ICON_NEW_TAB, "Abrir en otra pestaña", "") {
        actions.open_behind = Some(url);
        actions.close_column = true;
    }
    if item(ui, ICON_DELETE, "Eliminar", "") {
        actions.delete_bookmark = Some(index);
        actions.close_column = true;
    }
}

fn tab(app: &ChrustApp, ui: &mut egui::Ui, actions: &mut Actions, id: u64) {
    let Some(tab) = app.tabs.list.iter().find(|tab| tab.id == id) else {
        return;
    };
    heading(ui, &tab.title, actions);
    let several = app.tabs.list.len() > 1;
    if item(ui, ICON_COPY, "Duplicar", "") {
        actions.duplicate_tab = Some(id);
        actions.close_column = true;
    }
    if item(ui, ICON_STOP, "Cerrar", "Ctrl+W") {
        actions.close_tab = Some(id);
        actions.close_column = true;
    }
    if several && item(ui, ICON_STOP, "Cerrar las demás", "") {
        actions.close_other_tabs = Some(id);
        actions.close_column = true;
    }
    divider(ui);
    if item(ui, ICON_UNDO, "Reabrir pestaña cerrada", "Ctrl+Mayús+T") {
        actions.reopen_tab = true;
    }
}

// ---------- Piezas ----------

/// Título de la columna, con su aspa.
fn heading(ui: &mut egui::Ui, title: &str, actions: &mut Actions) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), Sense::hover());
    text_line(
        ui,
        rect.left_center() + egui::vec2(6.0, 0.0),
        title,
        semibold_font(14.5),
        pal().text,
        rect.width() - 46.0,
    );
    let close = small_icon_at(
        ui,
        ui.id().with("cerrar_columna"),
        rect.right_center() - egui::vec2(16.0, 0.0),
        ICON_STOP,
        "Cerrar",
    );
    actions.close_column |= close.clicked();
    ui.add_space(4.0);
}

fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 11.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, pal().border),
    );
}

fn item(ui: &mut egui::Ui, icon: &'static str, label: &str, keys: &str) -> bool {
    row(ui, icon, label, keys).clicked()
}

fn row(ui: &mut egui::Ui, icon: &'static str, label: &str, keys: &str) -> Response {
    row_with(ui, label, keys, |ui, rect| {
        icon_text(ui, rect.center(), icon, 14.0, pal().text);
    })
}

fn row_with(
    ui: &mut egui::Ui,
    label: &str,
    keys: &str,
    icon: impl FnOnce(&egui::Ui, Rect),
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), pal().hover);
    }
    let center = rect.left_center() + egui::vec2(18.0, 0.0);
    icon(ui, Rect::from_center_size(center, egui::vec2(16.0, 16.0)));
    let keys = ui.painter().text(
        rect.right_center() - egui::vec2(10.0, 0.0),
        Align2::RIGHT_CENTER,
        keys,
        FontId::proportional(11.5),
        pal().muted,
    );
    let left = rect.left_center() + egui::vec2(38.0, 0.0);
    let width = keys.left() - left.x - 8.0;
    text_line(ui, left, label, FontId::proportional(13.5), pal().text, width);
    response
}

fn switch_item(ui: &mut egui::Ui, label: &str, on: bool) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, label));
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), pal().hover);
    }
    text_line(
        ui,
        rect.left_center() + egui::vec2(8.0, 0.0),
        label,
        FontId::proportional(13.5),
        pal().text,
        rect.width() - 64.0,
    );
    paint_switch(ui, response.id, rect.right_center() - egui::vec2(28.0, 0.0), on);
    response.clicked()
}

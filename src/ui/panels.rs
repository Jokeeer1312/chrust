//! chrust://historial, chrust://marcadores y chrust://descargas.

use super::column::Column;
use super::page::{card, empty, frame, heading, list_row, nav_divider, nav_item};
use super::settings::Section;
use super::widgets::{button, icon_text, paint_favicon, page_icon, text_field, text_line, Kind};
use super::Actions;
use crate::app::ChrustApp;
use crate::data::{matches, DownloadState};
use crate::pages_internal::Page;
use crate::style::*;
use crate::system::{day_title, local_date, local_time, now, open_file, show_in_folder};
use eframe::egui::{self, FontId, Rect, Rounding};

/// Filas que se pintan a la vez; con la búsqueda se llega al resto.
const MAX_ROWS: usize = 300;

/// Las tres páginas comparten la navegación de la izquierda.
fn library(
    app: &mut ChrustApp,
    ui: &mut egui::Ui,
    actions: &mut Actions,
    current: Page,
    content: impl FnOnce(&mut ChrustApp, &mut egui::Ui, &mut Actions),
) {
    let mut chosen = None;
    let mut clear = false;
    let nav = |ui: &mut egui::Ui| {
        for page in [Page::History, Page::Bookmarks, Page::Downloads] {
            if nav_item(ui, page_icon(page), page.title(), page == current) && page != current {
                chosen = Some(page);
            }
        }
        nav_divider(ui);
        clear = nav_item(ui, ICON_DELETE, "Borrar datos de navegación", false);
    };
    frame(ui, current.title(), nav, |ui| content(app, ui, actions));
    if chosen.is_some() {
        actions.open_page = chosen;
    }
    if clear {
        actions.open_settings = Some(Section::Clear);
    }
}

fn search_box(ui: &mut egui::Ui, filter: &mut String, hint: &str) {
    text_field(ui, filter, hint, Some(ICON_SEARCH), ui.available_width());
    ui.add_space(24.0);
}

fn nothing_found(ui: &mut egui::Ui) {
    empty(ui, ICON_SEARCH, "Sin resultados", "Prueba con otras palabras.");
}

/// Icono, título y dirección en una línea.
fn web_line(app: &ChrustApp, ui: &egui::Ui, area: Rect, title: &str, url: &str) {
    let icon = Rect::from_center_size(
        area.left_center() + egui::vec2(8.0, 0.0),
        egui::vec2(16.0, 16.0),
    );
    paint_favicon(ui, &app.icons, url, icon);
    let short = url
        .trim_start_matches("https://")
        .trim_start_matches("www.")
        .trim_end_matches('/');
    let title = if title.is_empty() { short } else { title };
    let left = area.left_center() + egui::vec2(28.0, 0.0);
    let room = area.right() - left.x;
    let font = FontId::proportional(13.5);
    let end = text_line(ui, left, title, font, pal().text, room * 0.66);
    let detail = egui::pos2(end + 10.0, left.y);
    let font = FontId::proportional(12.0);
    text_line(ui, detail, short, font, pal().muted, area.right() - detail.x);
}

fn web_clicks(ui: &egui::Ui, response: &egui::Response, url: &str, actions: &mut Actions) {
    let command = ui.input(|i| i.modifiers.command);
    if response.middle_clicked() || response.clicked() && command {
        actions.open_behind = Some(url.to_string());
    } else if response.clicked() {
        actions.navigate_to = Some(url.to_string());
    }
}

// ---------- Historial ----------

pub(crate) fn history(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    library(app, ui, actions, Page::History, history_list);
}

fn history_list(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    if app.history.visits.is_empty() {
        empty(
            ui,
            ICON_HISTORY,
            "El historial está vacío",
            "Aquí aparecerán las páginas que visites.",
        );
        return;
    }
    search_box(ui, &mut app.filter, "Buscar en el historial");

    // Agrupadas por día, de la más reciente a la más antigua.
    let today = local_date(now());
    let yesterday = local_date(now().saturating_sub(86_400));
    let mut days: Vec<(String, Vec<usize>)> = Vec::new();
    let mut shown = 0;
    for (index, visit) in app.history.visits.iter().enumerate().rev() {
        if !matches(&app.filter, &visit.title, &visit.url) {
            continue;
        }
        if shown == MAX_ROWS {
            break;
        }
        shown += 1;
        let title = day_title(local_date(visit.time), today, yesterday);
        match days.last_mut() {
            Some((day, visits)) if *day == title => visits.push(index),
            _ => days.push((title, vec![index])),
        }
    }
    if days.is_empty() {
        nothing_found(ui);
        return;
    }

    let mut remove = None;
    for (day, visits) in &days {
        heading(ui, day, "");
        card(ui, |ui| {
            ui.add_space(6.0);
            for &index in visits {
                let visit = &app.history.visits[index];
                let buttons = [(ICON_STOP, "Quitar del historial")];
                let (response, pressed) = list_row(ui, index, 38.0, &buttons, |ui, mut area| {
                    let time = local_time(visit.time);
                    let font = FontId::proportional(12.0);
                    text_line(ui, area.left_center(), &time, font, pal().muted, 50.0);
                    area.min.x += 52.0;
                    web_line(app, ui, area, &visit.title, &visit.url);
                });
                web_clicks(ui, &response, &visit.url, actions);
                if pressed.is_some() {
                    remove = Some(index);
                }
            }
            ui.add_space(6.0);
        });
    }
    if shown == MAX_ROWS {
        heading(
            ui,
            "",
            "Se enseñan las 300 visitas más recientes. Para ver otras, usa el buscador.",
        );
    }
    if let Some(index) = remove {
        app.history.remove(index);
        app.history_dirty = true;
        app.save_history(true);
        app.forget_unused_icons();
    }
}

// ---------- Marcadores ----------

pub(crate) fn bookmarks(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    library(app, ui, actions, Page::Bookmarks, bookmark_list);
}

fn bookmark_list(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    if app.bookmarks.list.is_empty() {
        empty(
            ui,
            ICON_BOOKMARKS,
            "Todavía no hay marcadores",
            "Pulsa la estrella de la barra de direcciones (Ctrl+D) para guardar una web.",
        );
        return;
    }
    search_box(ui, &mut app.filter, "Buscar en los marcadores");
    let found: Vec<usize> = (0..app.bookmarks.list.len())
        .filter(|&index| {
            let mark = &app.bookmarks.list[index];
            matches(&app.filter, &mark.title, &mark.url)
        })
        .collect();
    if found.is_empty() {
        nothing_found(ui);
        return;
    }
    card(ui, |ui| {
        ui.add_space(6.0);
        for index in found {
            let mark = &app.bookmarks.list[index];
            let buttons = [(ICON_DELETE, "Eliminar"), (ICON_EDIT, "Editar")];
            let (response, pressed) = list_row(ui, index, 42.0, &buttons, |ui, area| {
                web_line(app, ui, area, &mark.title, &mark.url);
            });
            web_clicks(ui, &response, &mark.url, actions);
            match pressed {
                Some(0) => actions.delete_bookmark = Some(index),
                Some(_) => actions.toggle_column = Some(Column::Bookmark(index)),
                None if response.secondary_clicked() => {
                    actions.toggle_column = Some(Column::Bookmark(index));
                }
                None => {}
            }
        }
        ui.add_space(6.0);
    });
}

// ---------- Descargas ----------

pub(crate) fn size_text(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    let (value, unit) = if bytes >= 1e9 {
        (bytes / 1e9, "GB")
    } else if bytes >= 1e6 {
        (bytes / 1e6, "MB")
    } else {
        return format!("{:.0} KB", bytes / 1e3);
    };
    format!("{value:.1} {unit}").replace('.', ",")
}

pub(crate) fn downloads(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    library(app, ui, actions, Page::Downloads, |app, ui, _| {
        download_list(app, ui);
    });
}

fn download_list(app: &mut ChrustApp, ui: &mut egui::Ui) {
    if app.downloads.list.is_empty() {
        empty(
            ui,
            ICON_DOWNLOAD,
            "Todavía no hay descargas",
            "Aquí aparecerán los ficheros que descargues.",
        );
        return;
    }
    search_box(ui, &mut app.filter, "Buscar en las descargas");

    let mut remove = None;
    let mut cancel = None;
    let found: Vec<usize> = (0..app.downloads.list.len())
        .rev()
        .filter(|&index| {
            let item = &app.downloads.list[index];
            matches(&app.filter, file_name(&item.path), &item.url)
        })
        .take(MAX_ROWS)
        .collect();
    if found.is_empty() {
        nothing_found(ui);
        return;
    }
    card(ui, |ui| {
        ui.add_space(6.0);
        for index in found {
            let item = &app.downloads.list[index];
            let day = local_date(item.time).numeric();
            let detail = match item.state {
                DownloadState::Running if item.total > 0 => format!(
                    "{} de {}",
                    size_text(item.received),
                    size_text(item.total)
                ),
                DownloadState::Running => format!("{} descargados", size_text(item.received)),
                DownloadState::Completed => format!("{}  ·  {day}", size_text(item.received)),
                DownloadState::Failed => "Cancelada o interrumpida".to_string(),
            };
            let done = item.state == DownloadState::Completed;
            let running = item.state == DownloadState::Running;
            let buttons: &[(&'static str, &str)] = match item.state {
                DownloadState::Running => &[(ICON_STOP, "Cancelar")],
                DownloadState::Completed => &[
                    (ICON_STOP, "Quitar de la lista (el fichero no se borra)"),
                    (ICON_FOLDER, "Ver en la carpeta"),
                ],
                DownloadState::Failed => &[(ICON_STOP, "Quitar de la lista")],
            };
            let height = if running { 66.0 } else { 56.0 };
            let (response, pressed) = list_row(ui, index, height, buttons, |ui, area| {
                let center = area.left_center() + egui::vec2(16.0, 0.0);
                ui.painter().circle_filled(center, 17.0, pal().field);
                let color = if done { pal().accent } else { pal().muted };
                icon_text(ui, center, ICON_FILE, 15.0, color);
                let left = area.left() + 46.0;
                let room = area.right() - left;
                let top = area.top() + if running { 18.0 } else { 19.0 };
                let color = if item.state == DownloadState::Failed {
                    pal().muted
                } else {
                    pal().text
                };
                text_line(
                    ui,
                    egui::pos2(left, top),
                    file_name(&item.path),
                    FontId::proportional(14.0),
                    color,
                    room,
                );
                text_line(
                    ui,
                    egui::pos2(left, top + 19.0),
                    &detail,
                    FontId::proportional(12.0),
                    pal().muted,
                    room,
                );
                if running && item.total > 0 {
                    let part = (item.received as f32 / item.total as f32).clamp(0.0, 1.0);
                    let bar = Rect::from_min_size(
                        egui::pos2(left, top + 33.0),
                        egui::vec2(room, 4.0),
                    );
                    let mut filled = bar;
                    filled.set_width(room * part);
                    let radius = Rounding::same(2.0);
                    ui.painter().rect_filled(bar, radius, pal().border);
                    ui.painter().rect_filled(filled, radius, pal().accent);
                }
            });
            match pressed {
                Some(0) if running => cancel = Some(index),
                Some(0) => remove = Some(index),
                Some(_) => show_in_folder(&item.path),
                None if done && response.clicked() => open_file(&item.path),
                None => {}
            }
        }
        ui.add_space(6.0);
    });
    let clear = button(ui, "Vaciar la lista", Kind::Plain, true);
    ui.add_space(8.0);
    heading(ui, "", "Los ficheros descargados no se borran.");

    if let Some(index) = cancel {
        app.cancel_download(index);
    }
    if let Some(index) = remove {
        app.forget_downloads(|i, _| i != index);
    }
    if clear {
        app.forget_downloads(|_, _| false);
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamanos_y_nombres() {
        assert_eq!(size_text(1_500_000), "1,5 MB");
        assert_eq!(size_text(2_000), "2 KB");
        assert_eq!(size_text(-1), "0 KB");
        assert_eq!(file_name(r"C:\a\informe.pdf"), "informe.pdf");
    }
}

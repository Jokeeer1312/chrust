//! chrust://historial, chrust://marcadores y chrust://descargas.

use super::Actions;
use crate::app::ChrustApp;
use crate::data::{matches, DownloadState};
use crate::style::*;
use crate::system::{local_time, open_file, show_in_folder};
use eframe::egui::{self, RichText};

/// Filas que se pintan a la vez; con la búsqueda se llega al resto.
const MAX_ROWS: usize = 300;

/// Columna centrada con título y desplazamiento, común a las páginas propias.
pub(crate) fn frame(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(720.0);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(RichText::new(title).font(bold_font(28.0)).color(pal().text));
                    ui.add_space(14.0);
                    content(ui);
                    ui.add_space(24.0);
                });
            });
        });
}

fn search_box(ui: &mut egui::Ui, filter: &mut String) {
    ui.add(
        egui::TextEdit::singleline(filter)
            .hint_text("Buscar…")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(10.0);
}

/// Título que se puede pulsar y, debajo, el detalle.
fn entry(ui: &mut egui::Ui, title: &str, detail: &str) -> bool {
    let mut clicked = false;
    ui.vertical(|ui| {
        let title = if title.is_empty() { detail } else { title };
        clicked = ui
            .add(
                egui::Label::new(RichText::new(title).color(pal().text))
                    .truncate()
                    .sense(egui::Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked();
        ui.add(egui::Label::new(RichText::new(detail).size(12.0).color(pal().muted)).truncate());
    });
    clicked
}

/// Botones a la derecha y el texto ocupando lo que queda.
fn row(
    ui: &mut egui::Ui,
    buttons: impl FnOnce(&mut egui::Ui),
    text: impl FnOnce(&mut egui::Ui),
) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        buttons(ui);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), text);
    });
    ui.separator();
}

pub(crate) fn history(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    frame(ui, "Historial", |ui| {
        search_box(ui, &mut app.filter);
        if app.history.visits.is_empty() {
            ui.label("Todavía no hay nada.");
            return;
        }
        ui.horizontal(|ui| {
            if ui.button("Borrar datos de navegación…").clicked() {
                actions.open_page = Some(crate::pages_internal::Page::Settings);
            }
        });
        ui.add_space(8.0);

        let mut remove = None;
        let visits = app.history.visits.iter().enumerate().rev();
        for (index, visit) in visits
            .filter(|(_, v)| matches(&app.filter, &v.title, &v.url))
            .take(MAX_ROWS)
        {
            row(
                ui,
                |ui| {
                    if ui.button("Borrar").clicked() {
                        remove = Some(index);
                    }
                    ui.label(RichText::new(local_time(visit.time)).size(12.0).color(pal().muted));
                },
                |ui| {
                    if entry(ui, &visit.title, &visit.url) {
                        actions.navigate_to = Some(visit.url.clone());
                    }
                },
            );
        }
        if let Some(index) = remove {
            app.history.remove(index);
            app.history_dirty = true;
            app.save_history(true);
        }
    });
}

pub(crate) fn bookmarks(app: &mut ChrustApp, ui: &mut egui::Ui, actions: &mut Actions) {
    frame(ui, "Marcadores", |ui| {
        search_box(ui, &mut app.filter);
        if app.bookmarks.list.is_empty() {
            ui.label("Pulse la estrella de la barra de direcciones (Ctrl+D) para añadir uno.");
            return;
        }
        let mut remove = None;
        let mut renamed = false;
        for index in 0..app.bookmarks.list.len() {
            let mark = &app.bookmarks.list[index];
            if !matches(&app.filter, &mark.title, &mark.url) && app.renaming != Some(index) {
                continue;
            }
            let renaming = app.renaming == Some(index);
            let mut start = false;
            let mut done = false;
            let mut left = false;
            row(
                ui,
                |ui| {
                    if ui.button("Borrar").clicked() {
                        remove = Some(index);
                    }
                    if renaming {
                        done = ui.button("Guardar").clicked();
                    } else {
                        start = ui.button("Renombrar").clicked();
                    }
                },
                |ui| {
                    let mark = &mut app.bookmarks.list[index];
                    if renaming {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut mark.title)
                                .desired_width(f32::INFINITY),
                        );
                        left = response.lost_focus();
                    } else if entry(ui, &mark.title, &mark.url) {
                        actions.navigate_to = Some(mark.url.clone());
                    }
                },
            );
            if start {
                app.renaming = Some(index);
            }
            if done || left {
                app.renaming = None;
                renamed = true;
            }
        }
        if let Some(index) = remove {
            app.bookmarks.list.remove(index);
            app.renaming = None;
        }
        if remove.is_some() || renamed {
            app.save_bookmarks();
        }
    });
}

pub(crate) fn size_text(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    if bytes >= 1e9 {
        format!("{:.1} GB", bytes / 1e9)
    } else if bytes >= 1e6 {
        format!("{:.1} MB", bytes / 1e6)
    } else {
        format!("{:.0} KB", bytes / 1e3)
    }
}

pub(crate) fn downloads(app: &mut ChrustApp, ui: &mut egui::Ui) {
    frame(ui, "Descargas", |ui| {
        if app.downloads.list.is_empty() {
            ui.label("Todavía no hay descargas.");
            return;
        }
        let clear = ui
            .button("Vaciar la lista")
            .on_hover_text("Los ficheros descargados no se borran")
            .clicked();
        ui.add_space(8.0);

        let mut remove = None;
        let mut cancel = None;
        for (index, item) in app.downloads.list.iter().enumerate().rev().take(MAX_ROWS) {
            let name = item.path.rsplit('\\').next().unwrap_or(&item.path);
            let detail = match item.state {
                DownloadState::Running if item.total > 0 => format!(
                    "{} de {}",
                    size_text(item.received),
                    size_text(item.total)
                ),
                DownloadState::Running => size_text(item.received),
                DownloadState::Completed => {
                    format!("{}  ·  {}", size_text(item.received), local_time(item.time))
                }
                DownloadState::Failed => "Cancelada o interrumpida".to_string(),
            };
            row(
                ui,
                |ui| {
                    if item.state == DownloadState::Running {
                        if ui.button("Cancelar").clicked() {
                            cancel = Some(index);
                        }
                    } else if ui.button("Quitar").clicked() {
                        remove = Some(index);
                    }
                    if item.state == DownloadState::Completed {
                        if ui.button("Ver en carpeta").clicked() {
                            show_in_folder(&item.path);
                        }
                        if ui.button("Abrir").clicked() {
                            open_file(&item.path);
                        }
                    }
                },
                |ui| {
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(RichText::new(name).color(pal().text)).truncate())
                            .on_hover_text(format!("{}\n{}", item.path, item.url));
                        ui.label(RichText::new(detail).size(12.0).color(pal().muted));
                        if item.state == DownloadState::Running && item.total > 0 {
                            ui.add(
                                egui::ProgressBar::new(item.received as f32 / item.total as f32)
                                    .desired_height(5.0),
                            );
                        }
                    });
                },
            );
        }
        if let Some(index) = cancel {
            app.cancel_download(index);
        }
        if let Some(index) = remove {
            app.forget_downloads(|i, _| i != index);
        }
        if clear {
            app.forget_downloads(|_, _| false);
        }
    });
}

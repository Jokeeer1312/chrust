//! Lo que la aplicación hace con los datos: historial, marcadores, sugerencias,
//! descargas y borrado.

use crate::app::ChrustApp;
use crate::data::{self, Download, DownloadState, Suggestion};
use crate::engine::Event;
use crate::profile::{self, ClearOptions};
use crate::system;
use crate::urls::is_web_url;
use eframe::egui;
use std::time::{Duration, Instant};
use webview2_com::take_pwstr;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2DownloadOperation, COREWEBVIEW2_DOWNLOAD_STATE,
    COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
};
use windows_core::PWSTR;

const MAX_SUGGESTIONS: usize = 6;

/// Una descarga en curso: su sitio en la lista y el objeto de WebView2.
pub(crate) struct ActiveDownload {
    index: usize,
    operation: ICoreWebView2DownloadOperation,
    /// Pestaña vacía que se cierra al terminar: antes podría cortar la descarga.
    pub(crate) close_tab: Option<u64>,
}

impl ChrustApp {
    // ---------- Historial y marcadores ----------

    /// Apunta lo que han terminado de cargar las pestañas.
    pub(crate) fn record_history(&mut self) {
        for tab in &mut self.tabs.list {
            if tab.view.is_none() || tab.loading || !is_web_url(&tab.url) {
                continue;
            }
            if tab.recorded != tab.url {
                tab.recorded = tab.url.clone();
                self.history.record(&tab.url, &tab.title, system::now());
                self.history_dirty = true;
            } else if self.history.retitle(&tab.url, &tab.title) {
                self.history_dirty = true;
            }
        }
    }

    /// El historial cambia mucho: se guarda como mucho cada tres segundos.
    pub(crate) fn save_history(&mut self, force: bool) {
        let due = self.history_saved.elapsed() >= Duration::from_secs(3);
        if self.history_dirty && (due || force) {
            self.history_saved = Instant::now();
            match data::save(&self.history, &self.data_root.join("history.json")) {
                Ok(()) => self.history_dirty = false,
                Err(err) => self.notice = Some(format!("No se pudo guardar el historial: {err}")),
            }
        }
    }

    pub(crate) fn save_bookmarks(&mut self) {
        if let Err(err) = data::save(&self.bookmarks, &self.data_root.join("bookmarks.json")) {
            self.notice = Some(format!("No se pudieron guardar los marcadores: {err}"));
        }
    }

    pub(crate) fn toggle_bookmark(&mut self) {
        if self.page.is_some() {
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if is_web_url(&tab.url) {
            self.bookmarks.toggle(&tab.url, &tab.title);
            self.save_bookmarks();
        }
    }

    // ---------- Sugerencias ----------

    pub(crate) fn update_suggestions(&mut self) {
        self.suggestions = data::suggestions(
            &self.address,
            &self.history,
            &self.bookmarks,
            MAX_SUGGESTIONS,
        );
        self.selected_suggestion = None;
    }

    pub(crate) fn close_suggestions(&mut self) {
        self.suggestions.clear();
        self.selected_suggestion = None;
        self.suggestions_rect = egui::Rect::NOTHING;
    }

    pub(crate) fn selected(&self) -> Option<&Suggestion> {
        self.suggestions.get(self.selected_suggestion?)
    }

    /// Flechas arriba y abajo. Se llama antes de pintar el campo de texto.
    pub(crate) fn move_in_suggestions(&mut self, ctx: &egui::Context) {
        let count = self.suggestions.len() as isize;
        if count == 0 {
            return;
        }
        let step = ctx.input_mut(|input| {
            let down = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            let up = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            isize::from(down) - isize::from(up)
        });
        if step == 0 {
            return;
        }
        // -1 es "ninguna": lo tecleado.
        let current = self.selected_suggestion.map_or(-1, |index| index as isize);
        let next = (current + step + 1).rem_euclid(count + 1) - 1;
        self.selected_suggestion = usize::try_from(next).ok();
    }

    // ---------- Descargas ----------

    pub(crate) fn add_download(&mut self, operation: ICoreWebView2DownloadOperation) {
        let mut url = PWSTR::null();
        let mut path = PWSTR::null();
        unsafe {
            let _ = operation.Uri(&mut url);
            let _ = operation.ResultFilePath(&mut path);
        }
        self.downloads.list.push(Download {
            url: take_pwstr(url),
            path: take_pwstr(path),
            received: 0,
            total: 0,
            state: DownloadState::Running,
            time: system::now(),
        });
        self.active_downloads.push(ActiveDownload {
            index: self.downloads.list.len() - 1,
            operation,
            close_tab: None,
        });
        self.save_downloads();
    }

    /// Lee el avance de las que están en curso. Devuelve las pestañas que ya
    /// se pueden cerrar.
    pub(crate) fn poll_downloads(&mut self) -> Vec<u64> {
        let mut finished = false;
        let mut done_tabs = Vec::new();
        let list = &mut self.downloads.list;
        self.active_downloads.retain(|active| {
            let Some(item) = list.get_mut(active.index) else {
                return false;
            };
            let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
            let mut path = PWSTR::null();
            unsafe {
                let _ = active.operation.BytesReceived(&mut item.received);
                let _ = active.operation.TotalBytesToReceive(&mut item.total);
                if active.operation.State(&mut state).is_err() {
                    return true;
                }
                // La ruta puede cambiar si ya había un fichero con ese nombre.
                if active.operation.ResultFilePath(&mut path).is_ok() {
                    item.path = take_pwstr(path);
                }
            }
            if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                return true;
            }
            item.state = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                DownloadState::Completed
            } else {
                DownloadState::Failed
            };
            finished = true;
            done_tabs.extend(active.close_tab);
            false
        });
        if finished {
            self.save_downloads();
        }
        done_tabs
    }

    pub(crate) fn cancel_download(&mut self, index: usize) {
        for active in &self.active_downloads {
            if active.index == index {
                unsafe {
                    let _ = active.operation.Cancel();
                }
            }
        }
    }

    /// Quita de la lista (el fichero descargado no se toca).
    pub(crate) fn forget_downloads(&mut self, keep: impl Fn(usize, &Download) -> bool) {
        let mut kept = Vec::new();
        let mut moved = Vec::new();
        for (index, item) in std::mem::take(&mut self.downloads.list).into_iter().enumerate() {
            if item.state == DownloadState::Running || keep(index, &item) {
                moved.push((index, kept.len()));
                kept.push(item);
            }
        }
        self.downloads.list = kept;
        for active in &mut self.active_downloads {
            if let Some((_, new)) = moved.iter().find(|(old, _)| *old == active.index) {
                active.index = *new;
            }
        }
        self.save_downloads();
    }

    pub(crate) fn save_downloads(&mut self) {
        // Con descargas en curso no se recorta: se desplazarían sus índices.
        if self.active_downloads.is_empty() {
            self.downloads.trim();
        }
        if let Err(err) = data::save(&self.downloads, &self.data_root.join("downloads.json")) {
            self.notice = Some(format!("No se pudo guardar la lista de descargas: {err}"));
        }
    }

    // ---------- Borrar datos de navegación ----------

    pub(crate) fn clear_browsing_data(&mut self, options: ClearOptions) {
        let now = system::now();
        let since = options.range.map_or(0, |range| now.saturating_sub(range));
        if options.history {
            self.history.clear_since(since);
            self.history_dirty = true;
            self.save_history(true);
            self.tabs.forget_closed();
        }
        if options.downloads {
            self.forget_downloads(|_, item| item.time < since);
        }
        let Some(core) = self.core() else {
            self.clear_status =
                Some("El motor web no está listo; solo se ha borrado lo de Chrust.".to_string());
            return;
        };
        let factory = self.factory.clone();
        let started = profile::clear(&core, &options, now, move |ok| {
            factory.send(Event::Cleared(ok));
        });
        self.clear_status = Some(match started {
            Ok(()) => "Borrando…".to_string(),
            Err(err) => format!("No se pudo borrar: {err}"),
        });
    }
}

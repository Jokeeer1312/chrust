//! Las pestañas y lo que se hace con ellas: abrir, cerrar, cambiar y reabrir.

use crate::engine::{SharedNav, View};
use crate::START_URL;
use eframe::egui::TextureHandle;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Cuántas pestañas cerradas se pueden recuperar.
const MAX_CLOSED: usize = 25;

pub(crate) struct Tab {
    pub(crate) id: u64,
    /// Pestaña que abrió esta: al cerrarla se vuelve allí (inicios de sesión).
    pub(crate) opener: Option<u64>,
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) loading: bool,
    /// El que ha dado la página; si falta, vale el guardado de su sitio.
    pub(crate) icon: Option<TextureHandle>,
    /// Hay que cargarla aunque no esté a la vista (abierta en segundo plano).
    pub(crate) preload: bool,
    /// Estado que escriben los callbacks de su WebView2.
    pub(crate) shared: Arc<Mutex<SharedNav>>,
    /// `None` hasta que se muestra: las restauradas no se cargan de golpe.
    pub(crate) view: Option<View>,
    pub(crate) last_observed_url: String,
    /// Última dirección apuntada en el historial.
    pub(crate) recorded: String,
    /// Ha llegado a mostrar algún documento (no solo a descargar un fichero).
    pub(crate) committed: bool,
    pub(crate) suppress_poll_until: Option<Instant>,
}

impl Tab {
    pub(crate) fn new(id: u64, url: impl Into<String>, title: impl Into<String>) -> Self {
        let url = url.into();
        let mut title = title.into();
        if title.is_empty() {
            title = default_title(&url).to_string();
        }
        Self {
            id,
            opener: None,
            last_observed_url: url.clone(),
            url,
            title,
            recorded: String::new(),
            committed: false,
            loading: false,
            icon: None,
            preload: false,
            shared: Arc::default(),
            view: None,
            suppress_poll_until: None,
        }
    }
}

fn default_title(url: &str) -> &str {
    if url == START_URL {
        "Inicio"
    } else {
        "Nueva pestaña"
    }
}

/// Mueve un elemento a un hueco de la lista (`slot` cuenta los huecos con el
/// elemento todavía en su sitio). Devuelve si algo ha cambiado.
pub(crate) fn move_item<T>(list: &mut Vec<T>, from: usize, slot: usize) -> bool {
    if from >= list.len() || slot > list.len() || slot == from || slot == from + 1 {
        return false;
    }
    let item = list.remove(from);
    list.insert(if slot > from { slot - 1 } else { slot }, item);
    true
}

#[derive(Default)]
pub(crate) struct Tabs {
    pub(crate) list: Vec<Tab>,
    pub(crate) active: usize,
    /// (posición, dirección, título) de las cerradas; la última, al final.
    closed: Vec<(usize, String, String)>,
}

impl Tabs {
    pub(crate) fn active(&self) -> Option<&Tab> {
        self.list.get(self.active)
    }

    pub(crate) fn active_mut(&mut self) -> Option<&mut Tab> {
        self.list.get_mut(self.active)
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|tab| tab.id == id)
    }

    /// Añade la pestaña al final y la deja activa.
    pub(crate) fn push(&mut self, tab: Tab) {
        self.list.push(tab);
        self.active = self.list.len() - 1;
    }

    /// Añade la pestaña detrás de la activa, sin dejar esta.
    pub(crate) fn push_behind(&mut self, tab: Tab) {
        let index = (self.active + 1).min(self.list.len());
        self.list.insert(index, tab);
    }

    /// Lleva la pestaña `from` al hueco `slot`; la activa sigue siendo la misma.
    pub(crate) fn move_to(&mut self, from: usize, slot: usize) {
        let active = self.active().map(|tab| tab.id);
        move_item(&mut self.list, from, slot);
        self.active = active.and_then(|id| self.index_of(id)).unwrap_or(0);
    }

    pub(crate) fn activate(&mut self, id: u64) {
        if let Some(index) = self.index_of(id) {
            self.active = index;
        }
    }

    pub(crate) fn forget_closed(&mut self) {
        self.closed.clear();
    }

    pub(crate) fn close(&mut self, id: u64) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        let active_id = self.active().map(|tab| tab.id);
        let tab = self.list.remove(index);
        let download_only = tab.opener.is_some() && tab.view.is_some() && !tab.committed;
        if tab.url != "about:blank" && !download_only {
            self.closed.push((index, tab.url, tab.title));
            if self.closed.len() > MAX_CLOSED {
                self.closed.remove(0);
            }
        }

        // Si era la activa: a la que la abrió o, si no, a la vecina.
        let next = if active_id == Some(id) {
            tab.opener
                .filter(|opener| self.index_of(*opener).is_some())
                .or_else(|| {
                    let neighbour = index.min(self.list.len().saturating_sub(1));
                    self.list.get(neighbour).map(|tab| tab.id)
                })
        } else {
            active_id
        };
        self.active = next.and_then(|id| self.index_of(id)).unwrap_or(0);
    }

    /// Recupera la última cerrada en su sitio y la activa.
    pub(crate) fn reopen(&mut self, id: u64) -> bool {
        let Some((index, url, title)) = self.closed.pop() else {
            return false;
        };
        let index = index.min(self.list.len());
        self.list.insert(index, Tab::new(id, url, title));
        self.active = index;
        true
    }

    /// Avanza (`1`) o retrocede (`-1`) dando la vuelta.
    pub(crate) fn cycle(&mut self, step: isize) {
        let len = self.list.len() as isize;
        if len > 0 {
            self.active = (self.active as isize + step).rem_euclid(len) as usize;
        }
    }

    /// Ctrl+1…8 va a esa posición; Ctrl+9, a la última.
    pub(crate) fn select(&mut self, number: u8) {
        let index = if number == 9 {
            self.list.len().saturating_sub(1)
        } else {
            usize::from(number.saturating_sub(1))
        };
        if index < self.list.len() {
            self.active = index;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tres() -> Tabs {
        let mut tabs = Tabs::default();
        for id in 1..=3 {
            tabs.push(Tab::new(id, format!("https://{id}.example"), ""));
        }
        tabs
    }

    fn ids(tabs: &Tabs) -> Vec<u64> {
        tabs.list.iter().map(|tab| tab.id).collect()
    }

    #[test]
    fn cerrar_y_reabrir_en_su_sitio() {
        let mut tabs = tres();
        tabs.activate(2);
        tabs.close(2);
        assert_eq!(ids(&tabs), [1, 3]);
        assert_eq!(tabs.active().unwrap().id, 3);
        assert!(tabs.reopen(4));
        assert_eq!(ids(&tabs), [1, 4, 3]);
        assert_eq!(tabs.active().unwrap().url, "https://2.example");
        assert!(!tabs.reopen(5));
    }

    #[test]
    fn cerrar_otra_no_cambia_la_activa() {
        let mut tabs = tres();
        tabs.close(1);
        assert_eq!(tabs.active().unwrap().id, 3);
        tabs.close(3);
        tabs.close(2);
        assert!(tabs.list.is_empty());
        assert!(tabs.active().is_none());
    }

    #[test]
    fn una_emergente_devuelve_a_quien_la_abrio() {
        let mut tabs = tres();
        let mut popup = Tab::new(4, "about:blank", "");
        popup.opener = Some(1);
        tabs.push(popup);
        tabs.close(4);
        assert_eq!(tabs.active().unwrap().id, 1);
        // Una ventana en blanco no se puede "reabrir".
        assert!(!tabs.reopen(5));
    }

    #[test]
    fn ordenar_y_abrir_detras() {
        let mut tabs = tres();
        tabs.activate(1);
        tabs.move_to(0, 3);
        assert_eq!(ids(&tabs), [2, 3, 1]);
        assert_eq!(tabs.active().unwrap().id, 1);
        tabs.move_to(2, 1);
        assert_eq!(ids(&tabs), [2, 1, 3]);
        tabs.push_behind(Tab::new(4, "https://4.example", ""));
        assert_eq!(ids(&tabs), [2, 1, 4, 3]);
        assert_eq!(tabs.active().unwrap().id, 1);
        // Soltar en el mismo sitio no hace nada.
        assert!(!move_item(&mut vec![1, 2], 0, 1));
    }

    #[test]
    fn cambiar_de_pestana() {
        let mut tabs = tres();
        tabs.cycle(1);
        assert_eq!(tabs.active, 0);
        tabs.cycle(-1);
        assert_eq!(tabs.active, 2);
        tabs.select(1);
        assert_eq!(tabs.active, 0);
        tabs.select(9);
        assert_eq!(tabs.active, 2);
        tabs.select(7);
        assert_eq!(tabs.active, 2);
    }
}

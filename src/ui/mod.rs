//! Interfaz (egui). Un fichero por zona de la ventana.

pub(crate) mod bookmarks_bar;
pub(crate) mod column;
pub(crate) mod content;
pub(crate) mod notice;
pub(crate) mod page;
pub(crate) mod panels;
pub(crate) mod settings;
pub(crate) mod suggestions;
pub(crate) mod tabstrip;
pub(crate) mod toolbar;
pub(crate) mod widgets;
pub(crate) mod window;

use crate::pages_internal::Page;
use crate::settings::Settings;
use column::Column;
use settings::Section;

/// Lo que el usuario ha pedido en este fotograma.
#[derive(Default)]
pub(crate) struct Actions {
    pub(crate) navigate_to: Option<String>,
    /// Abrir en otra pestaña sin dejar la actual.
    pub(crate) open_behind: Option<String>,
    pub(crate) go_back: bool,
    pub(crate) go_forward: bool,
    pub(crate) reload: bool,
    pub(crate) stop: bool,
    pub(crate) go_home: bool,
    pub(crate) toggle_shield: bool,
    pub(crate) toggle_site_shield: bool,
    pub(crate) toggle_bookmark: bool,
    pub(crate) toggle_bookmarks_bar: bool,
    /// (de, a): mover un marcador en la barra.
    pub(crate) move_bookmark: Option<(usize, usize)>,
    pub(crate) delete_bookmark: Option<usize>,
    /// Abre la página o, si ya está a la vista, la cierra.
    pub(crate) open_page: Option<Page>,
    pub(crate) open_settings: Option<Section>,
    pub(crate) new_settings: Option<Settings>,
    pub(crate) new_tab: bool,
    pub(crate) reopen_tab: bool,
    /// Abre esa columna o, si ya lo está, la cierra.
    pub(crate) toggle_column: Option<Column>,
    pub(crate) close_column: bool,
    pub(crate) select_tab: Option<u64>,
    pub(crate) close_tab: Option<u64>,
    pub(crate) close_other_tabs: Option<u64>,
    pub(crate) duplicate_tab: Option<u64>,
    pub(crate) move_tab: Option<(usize, usize)>,
    pub(crate) check_updates: bool,
    pub(crate) restart_to_update: bool,
}

/// Dónde caería lo que se arrastra: el hueco más cercano al ratón entre las
/// piezas ya colocadas, y la posición horizontal de ese hueco.
pub(crate) fn drop_slot(rects: &[eframe::egui::Rect], x: f32) -> Option<(usize, f32)> {
    let last = rects.last()?;
    let slot = rects
        .iter()
        .position(|rect| x < rect.center().x)
        .unwrap_or(rects.len());
    let edge = rects.get(slot).map_or(last.right(), |rect| rect.left());
    Some((slot, edge))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Rect};

    #[test]
    fn hueco_donde_se_suelta() {
        let rects: Vec<Rect> = [0.0, 100.0, 200.0]
            .map(|x| Rect::from_min_size(pos2(x, 0.0), vec2(100.0, 20.0)))
            .to_vec();
        assert_eq!(drop_slot(&rects, 10.0), Some((0, 0.0)));
        assert_eq!(drop_slot(&rects, 160.0), Some((2, 200.0)));
        assert_eq!(drop_slot(&rects, 900.0), Some((3, 300.0)));
        assert_eq!(drop_slot(&[], 5.0), None);
    }
}

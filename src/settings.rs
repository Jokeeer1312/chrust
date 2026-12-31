//! Preferencias del usuario, guardadas en `settings.json`.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SearchEngine {
    #[default]
    Google,
    DuckDuckGo,
    Bing,
    Brave,
}

impl SearchEngine {
    pub(crate) const ALL: [Self; 4] = [Self::Google, Self::DuckDuckGo, Self::Bing, Self::Brave];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Bing => "Bing",
            Self::Brave => "Brave Search",
        }
    }

    /// Dirección de búsqueda, a la que se añade `?q=...`.
    pub(crate) fn search_url(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Bing => "https://www.bing.com/search",
            Self::Brave => "https://search.brave.com/search",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Appearance {
    /// El que tenga Windows.
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub(crate) const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::System => "Como Windows",
            Self::Light => "Claro",
            Self::Dark => "Oscuro",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum UiFont {
    #[default]
    SegoeUi,
    Arial,
    Tahoma,
    Georgia,
    Verdana,
    Consolas,
}

impl UiFont {
    pub(crate) const ALL: [Self; 6] = [
        Self::SegoeUi,
        Self::Arial,
        Self::Tahoma,
        Self::Georgia,
        Self::Verdana,
        Self::Consolas,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::SegoeUi => "Segoe UI",
            Self::Arial => "Arial",
            Self::Tahoma => "Tahoma",
            Self::Georgia => "Georgia",
            Self::Verdana => "Verdana",
            Self::Consolas => "Consolas",
        }
    }

    pub(crate) fn files(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::SegoeUi => ("segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"),
            Self::Arial => ("arial.ttf", "arialbd.ttf", "arialbd.ttf"),
            Self::Tahoma => ("tahoma.ttf", "tahomabd.ttf", "tahomabd.ttf"),
            Self::Georgia => ("georgia.ttf", "georgiab.ttf", "georgiab.ttf"),
            Self::Verdana => ("verdana.ttf", "verdanab.ttf", "verdanab.ttf"),
            Self::Consolas => ("consola.ttf", "consolab.ttf", "consolab.ttf"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub(crate) search_engine: SearchEngine,
    /// Vacía: la página de inicio de Chrust.
    pub(crate) home_page: String,
    pub(crate) shield_enabled: bool,
    /// Sitios en los que el bloqueador no actúa.
    pub(crate) shield_exceptions: Vec<String>,
    /// Rechazar los avisos de cookies (solo con el bloqueador encendido).
    pub(crate) reject_cookies: bool,
    /// Vacía: la carpeta "Descargas" del usuario.
    pub(crate) download_folder: String,
    pub(crate) save_passwords: bool,
    pub(crate) autofill: bool,
    pub(crate) appearance: Appearance,
    pub(crate) ui_font: UiFont,
    pub(crate) interface_scale: u8,
    pub(crate) bookmarks_bar: bool,
    /// Los sitios más visitados en la página de inicio.
    pub(crate) start_tiles: bool,
    /// Sitios quitados de esos accesos: no vuelven a salir.
    pub(crate) hidden_tiles: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_engine: SearchEngine::default(),
            home_page: String::new(),
            shield_enabled: true,
            shield_exceptions: Vec::new(),
            reject_cookies: true,
            download_folder: String::new(),
            save_passwords: true,
            autofill: true,
            appearance: Appearance::default(),
            ui_font: UiFont::default(),
            interface_scale: 100,
            bookmarks_bar: true,
            start_tiles: true,
            hidden_tiles: Vec::new(),
        }
    }
}

impl Settings {
    /// Si el fichero falta o está dañado se usan los valores por defecto.
    pub(crate) fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        fs::write(path, serde_json::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_guardan_y_se_recuperan() {
        let path = std::env::temp_dir().join("chrust-test-settings.json");
        let settings = Settings {
            search_engine: SearchEngine::Brave,
            home_page: "https://example.com".to_string(),
            shield_enabled: false,
            shield_exceptions: vec!["example.com".to_string()],
            ui_font: UiFont::Georgia,
            interface_scale: 120,
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn fichero_incompleto_o_danado() {
        let parcial: Settings = serde_json::from_str(r#"{"search_engine":"Bing"}"#).unwrap();
        assert_eq!(parcial.search_engine, SearchEngine::Bing);
        assert!(parcial.shield_enabled && parcial.bookmarks_bar && parcial.start_tiles);
        assert_eq!(parcial.ui_font, UiFont::SegoeUi);
        assert_eq!(parcial.interface_scale, 100);
        assert_eq!(
            Settings::load(Path::new("no-existe.json")),
            Settings::default()
        );
    }
}

//! Pestañas abiertas, guardadas en `session.json` para recuperarlas al abrir.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SessionTab {
    pub(crate) url: String,
    #[serde(default)]
    pub(crate) title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Session {
    pub(crate) tabs: Vec<SessionTab>,
    pub(crate) active: usize,
}

impl Session {
    /// Si el fichero falta o está dañado se empieza de cero.
    pub(crate) fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Se escribe aparte y se renombra: un cierre brusco no deja medio fichero.
    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        let temp = path.with_extension("tmp");
        fs::write(&temp, serde_json::to_string_pretty(self)?)?;
        fs::rename(temp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_guarda_y_se_recupera() {
        let path = std::env::temp_dir().join("chrust-test-session.json");
        let session = Session {
            tabs: vec![SessionTab {
                url: "https://example.com".to_string(),
                title: "Ejemplo".to_string(),
            }],
            active: 0,
        };
        session.save(&path).unwrap();
        // Guardar encima de uno que ya existe también tiene que funcionar.
        session.save(&path).unwrap();
        assert_eq!(Session::load(&path), session);
        fs::write(&path, "{a medias").unwrap();
        assert_eq!(Session::load(&path), Session::default());
        let _ = fs::remove_file(&path);
    }
}

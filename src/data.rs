//! Historial, marcadores, lista de descargas y las sugerencias de la barra.

use crate::urls::host_of;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::{fs, io, path::Path};

/// Visitas que se conservan; las más antiguas se van cayendo.
const MAX_VISITS: usize = 5000;
const MAX_DOWNLOADS: usize = 200;

/// Si el fichero falta o está dañado se empieza de cero. Uno dañado se aparta
/// antes, para no perderlo al guardar encima.
pub(crate) fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(text) = fs::read_to_string(path) else {
        return T::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        let _ = fs::copy(path, path.with_extension("danado"));
        T::default()
    })
}

/// Se escribe aparte y se renombra: un cierre brusco no deja medio fichero.
pub(crate) fn save<T: Serialize>(value: &T, path: &Path) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    fs::write(&temp, serde_json::to_string(value)?)?;
    fs::rename(temp, path)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Visit {
    pub(crate) url: String,
    pub(crate) title: String,
    /// Segundos desde 1970.
    pub(crate) time: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct History {
    /// La más reciente, al final.
    pub(crate) visits: Vec<Visit>,
}

impl History {
    pub(crate) fn record(&mut self, url: &str, title: &str, time: u64) {
        // Repetir la misma seguida solo actualiza la hora.
        if let Some(last) = self.visits.last_mut().filter(|visit| visit.url == url) {
            last.time = time;
            last.title = title.to_string();
            return;
        }
        self.visits.push(Visit {
            url: url.to_string(),
            title: title.to_string(),
            time,
        });
        if self.visits.len() > MAX_VISITS {
            self.visits.remove(0);
        }
    }

    /// El título suele llegar después que la dirección.
    pub(crate) fn retitle(&mut self, url: &str, title: &str) -> bool {
        match self.visits.iter_mut().rev().find(|visit| visit.url == url) {
            Some(visit) if visit.title != title => {
                visit.title = title.to_string();
                true
            }
            _ => false,
        }
    }

    pub(crate) fn remove(&mut self, index: usize) {
        if index < self.visits.len() {
            self.visits.remove(index);
        }
    }

    /// Borra lo visitado desde `since` (0: todo).
    pub(crate) fn clear_since(&mut self, since: u64) {
        self.visits.retain(|visit| visit.time < since);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Bookmark {
    pub(crate) url: String,
    pub(crate) title: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Bookmarks {
    pub(crate) list: Vec<Bookmark>,
}

impl Bookmarks {
    pub(crate) fn contains(&self, url: &str) -> bool {
        self.list.iter().any(|mark| mark.url == url)
    }

    /// Devuelve si lo ha añadido.
    pub(crate) fn toggle(&mut self, url: &str, title: &str) -> bool {
        if self.contains(url) {
            self.list.retain(|mark| mark.url != url);
            false
        } else {
            self.list.push(Bookmark {
                url: url.to_string(),
                title: title.to_string(),
            });
            true
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum DownloadState {
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Download {
    pub(crate) url: String,
    pub(crate) path: String,
    pub(crate) received: i64,
    /// -1 o 0 si el servidor no dice el tamaño.
    pub(crate) total: i64,
    pub(crate) state: DownloadState,
    pub(crate) time: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct DownloadList {
    /// La más reciente, al final.
    pub(crate) list: Vec<Download>,
}

impl DownloadList {
    /// Al arrancar, lo que quedó a medias ya no sigue bajando.
    pub(crate) fn interrupt_running(&mut self) {
        for item in &mut self.list {
            if item.state == DownloadState::Running {
                item.state = DownloadState::Failed;
            }
        }
    }

    pub(crate) fn trim(&mut self) {
        while self.list.len() > MAX_DOWNLOADS
            && self.list[0].state != DownloadState::Running
        {
            self.list.remove(0);
        }
    }
}

/// ¿Aparecen todas las palabras buscadas en el título o la dirección?
pub(crate) fn matches(query: &str, title: &str, url: &str) -> bool {
    let haystack = format!("{title} {url}").to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| haystack.contains(word))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Suggestion {
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) bookmarked: bool,
}

/// Sugerencias solo con datos propios: nada de lo que se teclea sale fuera.
/// Primero los marcadores; luego lo más visitado y, a igualdad, lo más reciente.
pub(crate) fn suggestions(
    query: &str,
    history: &History,
    bookmarks: &Bookmarks,
    limit: usize,
) -> Vec<Suggestion> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let mut found: Vec<Suggestion> = bookmarks
        .list
        .iter()
        .filter(|mark| matches(query, &mark.title, &mark.url))
        .map(|mark| Suggestion {
            url: mark.url.clone(),
            title: mark.title.clone(),
            bookmarked: true,
        })
        .take(limit)
        .collect();

    // dirección -> (veces, última posición)
    let mut seen: HashMap<&str, (usize, usize)> = HashMap::new();
    for (index, visit) in history.visits.iter().enumerate() {
        if matches(query, &visit.title, &visit.url) {
            let entry = seen.entry(&visit.url).or_default();
            entry.0 += 1;
            entry.1 = index;
        }
    }
    let mut ranked: Vec<_> = seen
        .into_iter()
        .filter(|(url, _)| !bookmarks.contains(url))
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    for (url, (_, index)) in ranked {
        if found.len() >= limit {
            break;
        }
        found.push(Suggestion {
            url: url.to_string(),
            title: history.visits[index].title.clone(),
            bookmarked: false,
        });
    }
    found
}

/// Accesos de la página de inicio, como (dirección, título): los sitios más
/// visitados y, si faltan, los marcadores, menos los quitados (`hidden`).
/// Llevan a la portada del sitio.
pub(crate) fn top_sites(
    history: &History,
    bookmarks: &Bookmarks,
    hidden: &[String],
    limit: usize,
) -> Vec<(String, String)> {
    struct Site {
        root: String,
        title: String,
        visits: usize,
        last: usize,
    }
    let mut sites: HashMap<String, Site> = HashMap::new();
    for (index, visit) in history.visits.iter().enumerate() {
        let host = host_of(&visit.url).filter(|host| !hidden.contains(host));
        let Some(host) = host else {
            continue;
        };
        let start = visit.url.find("://").map_or(0, |at| at + 3);
        let end = visit.url[start..]
            .find(['/', '?', '#'])
            .map_or(visit.url.len(), |at| start + at);
        let root = format!("{}/", &visit.url[..end]);
        let site = sites.entry(host.clone()).or_insert(Site {
            root: String::new(),
            title: host,
            visits: 0,
            last: 0,
        });
        // El título de la portada, si se ha pasado por ella.
        if visit.url == root && !visit.title.is_empty() {
            site.title.clone_from(&visit.title);
        }
        site.root = root;
        site.visits += 1;
        site.last = index;
    }
    let mut ranked: Vec<(String, Site)> = sites.into_iter().collect();
    ranked.sort_by_key(|(_, site)| std::cmp::Reverse((site.visits, site.last)));
    let mut hosts: Vec<String> = Vec::new();
    let mut found = Vec::new();
    for (host, site) in ranked.into_iter().take(limit) {
        hosts.push(host);
        found.push((site.root, site.title));
    }
    for mark in &bookmarks.list {
        if found.len() >= limit {
            break;
        }
        let new = |host: &String| !hosts.contains(host) && !hidden.contains(host);
        if let Some(host) = host_of(&mark.url).filter(new) {
            hosts.push(host.clone());
            let title = if mark.title.is_empty() { host } else { mark.title.clone() };
            found.push((mark.url.clone(), title));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn historial() {
        let mut history = History::default();
        history.record("https://a.example", "A", 10);
        history.record("https://a.example", "A", 20);
        history.record("https://b.example", "B", 30);
        assert_eq!(history.visits.len(), 2);
        assert!(history.retitle("https://a.example", "Otra"));
        assert!(!history.retitle("https://a.example", "Otra"));
        history.clear_since(25);
        assert_eq!(history.visits.len(), 1);
        history.clear_since(0);
        assert!(history.visits.is_empty());
    }

    #[test]
    fn sugerencias_marcadores_primero_y_luego_lo_mas_visitado() {
        let mut history = History::default();
        history.record("https://rust-lang.org", "Rust", 1);
        history.record("https://doc.rust-lang.org", "Docs de Rust", 2);
        history.record("https://rust-lang.org", "Rust", 3);
        history.record("https://example.com", "Otra cosa", 4);
        let mut bookmarks = Bookmarks::default();
        bookmarks.toggle("https://crates.io", "Crates de Rust");

        let urls: Vec<_> = suggestions("RUST", &history, &bookmarks, 6)
            .into_iter()
            .map(|s| s.url)
            .collect();
        assert_eq!(
            urls,
            [
                "https://crates.io",
                "https://rust-lang.org",
                "https://doc.rust-lang.org"
            ]
        );
        assert_eq!(suggestions("docs rust", &history, &bookmarks, 6).len(), 1);
        assert!(suggestions("  ", &history, &bookmarks, 6).is_empty());
        bookmarks.toggle("https://crates.io", "");
        assert!(bookmarks.list.is_empty());
    }

    #[test]
    fn accesos_de_la_pagina_de_inicio() {
        let mut history = History::default();
        history.record("https://www.a.example/uno", "Uno", 1);
        history.record("http://ñ.example", "Con tilde", 0);
        history.record("https://b.example", "Portada sin barra", 2);
        history.record("https://www.a.example/", "Sitio A", 3);
        history.record("https://www.a.example/dos?x", "Dos", 4);
        let mut bookmarks = Bookmarks::default();
        bookmarks.toggle("https://a.example/otra", "Repetido");
        bookmarks.toggle("https://c.example/pagina", "Sitio C");
        let pair = |url: &str, title: &str| (url.to_string(), title.to_string());
        assert_eq!(
            top_sites(&history, &bookmarks, &[], 10),
            [
                pair("https://www.a.example/", "Sitio A"),
                pair("https://b.example/", "b.example"),
                pair("http://ñ.example/", "ñ.example"),
                pair("https://c.example/pagina", "Sitio C"),
            ]
        );
        assert_eq!(top_sites(&history, &bookmarks, &[], 1).len(), 1);
        // Los quitados no vuelven, vengan del historial o de los marcadores.
        let hidden = ["a.example", "c.example"].map(String::from);
        let left = top_sites(&history, &bookmarks, &hidden, 10);
        assert_eq!(left.len(), 2);
        assert!(left.iter().all(|(url, _)| !url.contains("a.example/")));
    }

    #[test]
    fn un_fichero_danado_se_aparta() {
        let path = std::env::temp_dir().join("chrust-test-marcadores.json");
        fs::write(&path, "{roto").unwrap();
        let loaded: Bookmarks = load(&path);
        assert!(loaded.list.is_empty());
        let copy = path.with_extension("danado");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "{roto");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&copy);
    }
}

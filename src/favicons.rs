//! Iconos de las webs. Los entrega WebView2 (`GetFavicon`) y se guardan por
//! sitio en la carpeta `favicons`, para enseñarlos también en marcadores,
//! historial, sugerencias y la página de inicio sin volver a pedirlos.

use crate::style::is_dark;
use crate::urls::host_of;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Un icono mayor que esto no es un icono.
const MAX_BYTES: usize = 512 * 1024;

pub(crate) struct Favicons {
    dir: PathBuf,
    /// Por sitio; `None`: ya se ha mirado y no hay.
    cache: RefCell<HashMap<String, Option<TextureHandle>>>,
    /// El monograma, claro y oscuro.
    logo: RefCell<[Option<TextureHandle>; 2]>,
}

impl Favicons {
    pub(crate) fn new(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        Self {
            dir,
            cache: RefCell::default(),
            logo: RefCell::default(),
        }
    }

    /// El icono guardado del sitio de `url`, si lo hay.
    pub(crate) fn get(&self, ctx: &egui::Context, url: &str) -> Option<TextureHandle> {
        let host = host_of(url)?;
        if let Some(known) = self.cache.borrow().get(&host) {
            return known.clone();
        }
        let texture = fs::read(self.dir.join(file_name(&host)))
            .ok()
            .and_then(|png| texture(ctx, &host, &png));
        self.cache.borrow_mut().insert(host, texture.clone());
        texture
    }

    /// Guarda el icono que acaba de dar una página y devuelve su textura.
    pub(crate) fn store(
        &self,
        ctx: &egui::Context,
        url: &str,
        png: &[u8],
    ) -> Option<TextureHandle> {
        let host = host_of(url)?;
        if png.len() > MAX_BYTES {
            return None;
        }
        let texture = texture(ctx, &host, png)?;
        let path = self.dir.join(file_name(&host));
        if fs::read(&path).map_or(true, |old| old != png) {
            let _ = fs::write(path, png);
        }
        self.cache
            .borrow_mut()
            .insert(host, Some(texture.clone()));
        Some(texture)
    }

    /// Nombre del fichero del icono, si existe: lo usa la página de inicio.
    pub(crate) fn file_for(&self, url: &str) -> Option<String> {
        let name = file_name(&host_of(url)?);
        self.dir.join(&name).is_file().then_some(name)
    }

    /// Borra los iconos de los sitios que ya no están en ninguna lista: tras
    /// borrar el historial, delatarían lo visitado.
    pub(crate) fn retain<'a>(&self, urls: impl Iterator<Item = &'a str>) {
        let hosts: HashSet<String> = urls.filter_map(host_of).collect();
        let files: HashSet<String> = hosts.iter().map(|host| file_name(host)).collect();
        self.cache.borrow_mut().retain(|host, _| hosts.contains(host));
        remove_others(&self.dir, &files);
    }

    pub(crate) fn logo(&self, ctx: &egui::Context) -> Option<TextureHandle> {
        let mut logos = self.logo.borrow_mut();
        let slot = &mut logos[usize::from(is_dark())];
        if slot.is_none() {
            let icon = crate::style::app_icon();
            let size = [icon.width as usize, icon.height as usize];
            if size[0] == 0 {
                return None;
            }
            let image = ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
            *slot = Some(ctx.load_texture("logo", image, options()));
        }
        slot.clone()
    }
}

fn remove_others(dir: &Path, keep: &HashSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".png") && !keep.contains(&name) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn options() -> TextureOptions {
    TextureOptions {
        mipmap_mode: Some(egui::TextureFilter::Linear),
        ..TextureOptions::LINEAR
    }
}

fn texture(ctx: &egui::Context, host: &str, png: &[u8]) -> Option<TextureHandle> {
    let icon = eframe::icon_data::from_png_bytes(png).ok()?;
    let size = [icon.width as usize, icon.height as usize];
    if size.contains(&0) || size.iter().any(|side| *side > 1024) {
        return None;
    }
    let image = ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    Some(ctx.load_texture(format!("favicon:{host}"), image, options()))
}

/// Los dos puntos del puerto no valen en un nombre de fichero de Windows.
fn file_name(host: &str) -> String {
    let safe: String = host
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-') {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    format!("{safe}.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_de_fichero_seguros() {
        assert_eq!(file_name("example.com"), "example.com.png");
        assert_eq!(file_name("localhost:8080"), "localhost_8080.png");
        assert_eq!(file_name("../a"), ".._a.png");
    }

    #[test]
    fn se_borran_solo_los_que_sobran() {
        let dir = std::env::temp_dir().join("chrust-test-favicons");
        let icons = Favicons::new(dir.clone());
        for host in ["a.example", "b.example"] {
            fs::write(dir.join(file_name(host)), "x").unwrap();
        }
        icons.retain(["https://a.example/pagina"].into_iter());
        assert!(icons.file_for("https://www.a.example/").is_some());
        assert!(icons.file_for("https://b.example/").is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}

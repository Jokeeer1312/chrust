use crate::settings::SearchEngine;

/// Un acceso de la página de inicio.
pub struct Tile {
    pub url: String,
    pub title: String,
    /// Ruta de su icono, relativa a la página.
    pub icon: Option<String>,
}

/// Página de inicio con el formulario apuntando al buscador elegido.
pub fn start_page_html(engine: SearchEngine, tiles: &[Tile]) -> String {
    START_PAGE_HTML
        .replace("{{BUSCAR}}", engine.search_url())
        .replace("{{BUSCADOR}}", engine.name())
        // Lo último: los títulos los ponen las webs y podrían llevar marcas.
        .replace("{{ACCESOS}}", &tiles_html(tiles))
}

fn tiles_html(tiles: &[Tile]) -> String {
    let mut html = String::new();
    for tile in tiles {
        let title = escape(&tile.title);
        let icon = match &tile.icon {
            Some(path) => format!(r#"<img src="{}" alt="">"#, escape(path)),
            None => {
                let letter = tile.title.chars().find(|c| c.is_alphanumeric());
                let letter: String = letter.unwrap_or('·').to_uppercase().collect();
                format!("<b>{}</b>", escape(&letter))
            }
        };
        html.push_str(&format!(
            r#"<a href="{}" title="{title}"><span>{icon}</span><em>{title}</em></a>"#,
            escape(&tile.url)
        ));
    }
    html
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Página de inicio local que se muestra dentro del WebView2.
const START_PAGE_HTML: &str = r##"<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>Inicio</title>
<style>
  :root { --bg: #fbfaf7; --field: #f1eee7; --hover: #e6e2d9; --border: #e3dfd6; --text: #22201d;
          --muted: #7a756c; --accent: #c4522d; --tile: #f4f1ea; --letter: #1c1b19; }
  @media (prefers-color-scheme: dark) {
    :root { --bg: #1c1b19; --field: #2c2a26; --hover: #37342f; --border: #37342f; --text: #f4f1ea;
            --muted: #9a948a; --accent: #e0744c; --tile: #2c2a26; --letter: #f4f1ea; }
  }
  * { box-sizing: border-box; }
  body { margin: 0; min-height: 100vh; display: flex; flex-direction: column;
         align-items: center; gap: 30px; padding: 15vh 24px 40px;
         background: var(--bg); color: var(--text);
         font-family: "Segoe UI", system-ui, sans-serif; }
  .brand { display: flex; align-items: center; gap: 14px; font-size: 34px;
           font-weight: 600; letter-spacing: -1px; }
  form { position: relative; width: min(580px, 100%); }
  form svg { position: absolute; left: 18px; top: 16px; color: var(--muted); }
  input { width: 100%; height: 50px; padding: 0 22px 0 48px; border-radius: 25px;
          border: 1px solid var(--border); background: var(--field); color: var(--text);
          font: inherit; font-size: 15px; outline: none; }
  input:hover { background: var(--hover); }
  input:focus { border-color: var(--accent); background: var(--bg);
                box-shadow: 0 0 0 1px var(--accent); }
  input::placeholder { color: var(--muted); }
  nav { display: flex; flex-wrap: wrap; justify-content: center; gap: 6px;
        width: min(610px, 100%); }
  nav a { width: 116px; padding: 14px 8px 12px; border-radius: 14px; text-align: center;
          color: var(--text); text-decoration: none; outline: none; }
  nav a:hover, nav a:focus-visible { background: var(--field); }
  nav span { display: flex; align-items: center; justify-content: center; width: 48px;
             height: 48px; margin: 0 auto 9px; border-radius: 50%; background: var(--field); }
  nav a:hover span { background: var(--hover); }
  nav img { width: 24px; height: 24px; object-fit: contain; }
  nav b { font-size: 18px; font-weight: 600; color: var(--accent); }
  nav em { display: block; overflow: hidden; font-size: 12.5px; font-style: normal;
           white-space: nowrap; text-overflow: ellipsis; }
</style>
</head>
<body>
  <div class="brand">
    <svg width="54" height="54" viewBox="0 0 64 64" aria-hidden="true">
      <rect width="64" height="64" rx="15" fill="var(--tile)"/>
      <text x="31" y="45" text-anchor="middle" font-family="Georgia, serif" font-size="40" fill="var(--letter)">c</text>
      <circle cx="47" cy="43" r="4" fill="var(--accent)"/>
    </svg>
    chrust
  </div>
  <form action="{{BUSCAR}}" method="get" autocomplete="off">
    <svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true">
      <circle cx="7.5" cy="7.5" r="5.2"/><path d="M11.5 11.5 16 16"/>
    </svg>
    <input type="search" name="q" placeholder="Busca en {{BUSCADOR}}" autofocus aria-label="Buscar">
  </form>
  <nav aria-label="Accesos">{{ACCESOS}}</nav>
</body>
</html>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pagina_de_inicio_usa_el_buscador_elegido() {
        let html = start_page_html(SearchEngine::Brave, &[]);
        assert!(html.contains("https://search.brave.com/search"));
        assert!(html.contains("Busca en Brave Search"));
        assert!(!html.contains("google") && !html.contains("{{"));
    }

    #[test]
    fn los_titulos_de_las_webs_no_meten_codigo() {
        let tile = Tile {
            url: "https://a.example/?a=1&b=\"><script>".to_string(),
            title: "<script>alert('x')</script>".to_string(),
            icon: None,
        };
        let html = start_page_html(SearchEngine::Google, &[tile]);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("<b>S</b>"));
    }
}

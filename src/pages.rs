use crate::settings::SearchEngine;

/// Un acceso de la página de inicio.
pub struct Tile {
    pub url: String,
    pub title: String,
    pub site: String,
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
            r#"<div><a href="{}" title="{title}"><span>{icon}</span><em>{title}</em></a><button data-sitio="{}" title="Quitar" aria-label="Quitar {title}">{CROSS}</button></div>"#,
            escape(&tile.url),
            escape(&tile.site)
        ));
    }
    html
}

const CROSS: &str = r#"<svg width="8" height="8" viewBox="0 0 8 8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><path d="M1 1 7 7M7 1 1 7"/></svg>"#;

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
  nav div { position: relative; width: 116px; }
  nav a { display: block; padding: 14px 8px 12px; border-radius: 14px; text-align: center;
          color: var(--text); text-decoration: none; outline: none; }
  nav div:hover a, nav a:focus-visible { background: var(--field); }
  nav span { display: flex; align-items: center; justify-content: center; width: 48px;
             height: 48px; margin: 0 auto 9px; border-radius: 50%; background: var(--field); }
  nav div:hover span { background: var(--hover); }
  button { font: inherit; color: var(--muted); background: none; border: 0; cursor: pointer; }
  nav button { position: absolute; top: 6px; right: 6px; width: 22px; height: 22px; padding: 0;
               border-radius: 50%; opacity: 0; }
  nav div:hover button, nav button:focus-visible { opacity: 1; }
  nav button:hover { background: var(--border); color: var(--text); }
  #aviso { position: fixed; left: 24px; bottom: 20px; padding: 11px 8px 11px 18px; font-size: 13px;
           border: 1px solid var(--border); border-radius: 22px; background: var(--field); }
  #aviso button { color: var(--accent); font-weight: 600; padding: 2px 10px; }
  #personalizar { position: fixed; right: 24px; bottom: 20px; padding: 9px 16px; font-size: 13px;
                  border-radius: 20px; }
  #personalizar:hover { background: var(--field); color: var(--text); }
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
  <div id="aviso" role="status" hidden>Acceso quitado <button id="deshacer">Deshacer</button></div>
  <button id="personalizar">Personalizar</button>
<script>
  // Chrust recarga la página al quitar un acceso: el aviso se recuerda aparte.
  const pedir = orden => window.chrome.webview.postMessage("chrust-inicio:" + orden);
  const aviso = document.getElementById("aviso");
  if (sessionStorage.getItem("quitado")) {
    sessionStorage.removeItem("quitado");
    aviso.hidden = false;
    setTimeout(() => { aviso.hidden = true; }, 8000);
  }
  document.querySelector("nav").addEventListener("click", evento => {
    const boton = evento.target.closest("button");
    if (!boton) return;
    sessionStorage.setItem("quitado", "1");
    boton.parentElement.remove();
    pedir("quitar:" + boton.dataset.sitio);
  });
  document.getElementById("deshacer").addEventListener("click", () => pedir("deshacer"));
  document.getElementById("personalizar").addEventListener("click", () => pedir("personalizar"));
</script>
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
            site: "a.example".to_string(),
            icon: None,
        };
        let html = start_page_html(SearchEngine::Google, &[tile]);
        // El único script es el de la propia página.
        assert_eq!(html.matches("<script>").count(), 1);
        assert!(html.contains(r#"data-sitio="a.example""#));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("<b>S</b>"));
    }
}

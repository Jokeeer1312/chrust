use crate::settings::SearchEngine;

/// Página de inicio con el formulario apuntando al buscador elegido.
pub fn start_page_html(engine: SearchEngine) -> String {
    START_PAGE_HTML
        .replace("https://www.google.com/search", engine.search_url())
        .replace(
            "Busca en Google o escribe una dirección…",
            &format!("Busca en {}…", engine.name()),
        )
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
  :root { --bg: #fbfaf7; --field: #f1eee7; --border: #e3dfd6; --text: #22201d;
          --muted: #7a756c; --accent: #c4522d; --tile: #f4f1ea; --letter: #1c1b19; }
  @media (prefers-color-scheme: dark) {
    :root { --bg: #1c1b19; --field: #2c2a26; --border: #37342f; --text: #f4f1ea;
            --muted: #9a948a; --accent: #e0744c; --tile: #2c2a26; --letter: #f4f1ea; }
  }
  * { box-sizing: border-box; }
  body { margin: 0; min-height: 100vh; display: flex; flex-direction: column;
         align-items: center; justify-content: center; gap: 28px; padding: 24px;
         background: var(--bg); color: var(--text);
         font-family: "Segoe UI", system-ui, sans-serif; }
  .brand { display: flex; align-items: center; gap: 14px; font-size: 32px;
           font-weight: 600; letter-spacing: -1px; }
  form { width: min(520px, 100%); }
  input { width: 100%; height: 46px; padding: 0 18px; border-radius: 10px;
          border: 1px solid var(--border); background: var(--field); color: var(--text);
          font: inherit; font-size: 15px; outline: none; }
  input:focus { border-color: var(--accent); }
  input::placeholder { color: var(--muted); }
</style>
</head>
<body>
  <div class="brand">
    <svg width="52" height="52" viewBox="0 0 64 64" aria-hidden="true">
      <rect width="64" height="64" rx="15" fill="var(--tile)"/>
      <text x="31" y="45" text-anchor="middle" font-family="Georgia, serif" font-size="40" fill="var(--letter)">c</text>
      <circle cx="47" cy="43" r="4" fill="var(--accent)"/>
    </svg>
    chrust
  </div>
  <form action="https://www.google.com/search" method="get" autocomplete="off">
    <input type="search" name="q" placeholder="Busca en Google o escribe una dirección…" autofocus aria-label="Buscar">
  </form>
</body>
</html>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pagina_de_inicio_usa_el_buscador_elegido() {
        let html = start_page_html(SearchEngine::Brave);
        assert!(html.contains("https://search.brave.com/search"));
        assert!(html.contains("Busca en Brave Search"));
        assert!(!html.contains("google"));
    }
}

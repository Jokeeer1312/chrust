use crate::settings::SearchEngine;

/// Página de inicio con el formulario apuntando al buscador elegido.
pub fn start_page_html(engine: SearchEngine) -> String {
    START_PAGE_HTML
        .replace("{{VERSION}}", crate::VERSION)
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
<title>Inicio</title>
<style>
  :root {
    --bg: #090b12;
    --panel: rgba(22, 26, 40, 0.72);
    --panel-solid: #151927;
    --panel-hover: #1d2336;
    --border: rgba(255, 255, 255, 0.08);
    --border-strong: rgba(255, 255, 255, 0.16);
    --text: #eceff7;
    --muted: #8c92aa;
    --accent: #ff6080;
    --accent-2: #ffaa78;
    --violet: #8b7cf6;
    --green: #74e4a8;
  }
  * { box-sizing: border-box; }
  html, body { min-height: 100%; margin: 0; }
  body {
    background: var(--bg);
    color: var(--text);
    font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 40px 22px;
    position: relative;
    overflow-x: hidden;
  }
  body::before {
    content: "";
    position: fixed;
    inset: 0;
    background:
      radial-gradient(620px 360px at 18% 8%, rgba(139, 124, 246, 0.22), transparent 65%),
      radial-gradient(680px 400px at 86% 12%, rgba(255, 96, 128, 0.20), transparent 65%),
      radial-gradient(560px 420px at 50% 100%, rgba(46, 196, 182, 0.10), transparent 70%);
    pointer-events: none;
  }
  body::after {
    content: "";
    position: fixed;
    inset: 0;
    background-image: linear-gradient(rgba(255, 255, 255, 0.025) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255, 255, 255, 0.025) 1px, transparent 1px);
    background-size: 46px 46px;
    mask-image: radial-gradient(circle at 50% 35%, black, transparent 78%);
    -webkit-mask-image: radial-gradient(circle at 50% 35%, black, transparent 78%);
    pointer-events: none;
  }
  main {
    position: relative;
    width: min(880px, 100%);
    text-align: center;
    animation: rise 0.45s ease-out both;
  }
  @keyframes rise {
    from { opacity: 0; transform: translateY(10px); }
    to { opacity: 1; transform: translateY(0); }
  }
  .brand {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    margin-bottom: 30px;
  }
  .mark {
    width: 42px; height: 42px;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #ff6080 0%, #ff8d84 55%, #ffaa78 100%);
    box-shadow: 0 10px 30px rgba(255, 96, 128, 0.35), inset 0 1px 0 rgba(255, 255, 255, 0.35);
  }
  .wordmark {
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.6px;
    color: var(--text);
  }
  .wordmark span { color: var(--accent); }
  .ver {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--muted);
    border: 1px solid var(--border);
    background: rgba(255, 255, 255, 0.04);
    padding: 4px 9px;
    border-radius: 999px;
  }
  .hero {
    font-size: clamp(30px, 5vw, 46px);
    font-weight: 700;
    letter-spacing: -1.4px;
    line-height: 1.12;
    margin: 0 0 12px;
  }
  .hero em {
    font-style: normal;
    background: linear-gradient(110deg, #ff8fa6, #ff6080 45%, #ffaa78);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .sub {
    color: var(--muted);
    font-size: 15.5px;
    line-height: 1.5;
    margin: 0 auto 30px;
    max-width: 540px;
  }
  form {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 7px 7px 16px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 18px;
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.05);
    transition: border-color .18s, box-shadow .18s, background .18s;
  }
  form:focus-within {
    background: rgba(24, 29, 46, 0.9);
    border-color: rgba(255, 96, 128, 0.75);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.5), 0 0 0 4px rgba(255, 96, 128, 0.16);
  }
  form svg { flex: 0 0 auto; color: var(--muted); }
  input[type="search"] {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: 0;
    outline: none;
    color: var(--text);
    font-family: inherit;
    font-size: 16.5px;
    padding: 11px 4px;
  }
  input[type="search"]::placeholder { color: #7a819b; }
  button[type="submit"] {
    border: 0;
    border-radius: 12px;
    background: linear-gradient(135deg, #ff6080, #ff8d84 60%, #ffaa78);
    color: #fff;
    font-family: inherit;
    font-weight: 700;
    font-size: 14.5px;
    padding: 11px 22px;
    cursor: pointer;
    box-shadow: 0 8px 22px rgba(255, 96, 128, 0.3);
    transition: transform .12s, box-shadow .12s, filter .12s;
  }
  button[type="submit"]:hover { filter: brightness(1.08); transform: translateY(-1px); }
  button[type="submit"]:active { transform: translateY(0); filter: brightness(0.96); }

  .shield-bar {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 8px 18px;
    margin: 26px 0 22px;
    padding: 11px 18px;
    border-radius: 14px;
    border: 1px solid rgba(116, 228, 168, 0.18);
    background: rgba(21, 48, 37, 0.42);
    color: #a9e9c6;
    font-size: 12.8px;
    font-weight: 600;
  }
  .shield-bar .item { display: inline-flex; align-items: center; gap: 7px; white-space: nowrap; }
  .shield-bar .sep { width: 1px; height: 13px; background: rgba(116, 228, 168, 0.22); }
  .pulse {
    width: 8px; height: 8px; border-radius: 50%;
    background: var(--green);
    box-shadow: 0 0 0 4px rgba(116, 228, 168, 0.14), 0 0 12px rgba(116, 228, 168, 0.7);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 11px;
    text-align: left;
  }
  .card {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 13px 14px;
    border-radius: 14px;
    background: var(--panel);
    border: 1px solid var(--border);
    color: var(--text);
    text-decoration: none;
    font-weight: 600;
    font-size: 13.8px;
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    transition: transform .14s ease, background .14s, border-color .14s, box-shadow .14s;
  }
  .card:hover {
    background: var(--panel-hover);
    border-color: var(--border-strong);
    transform: translateY(-3px);
    box-shadow: 0 14px 28px rgba(0, 0, 0, 0.35);
  }
  .icon {
    width: 32px; height: 32px;
    flex: 0 0 32px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    font-weight: 700;
    font-size: 14px;
    color: #fff;
    letter-spacing: -0.3px;
  }
  .g { background: linear-gradient(135deg, #4285f4, #34a853 55%, #fbbc05 80%, #ea4335); }
  .yt { background: linear-gradient(135deg, #ff0033, #c40024); }
  .wk { background: linear-gradient(135deg, #54596b, #2f3340); }
  .gh { background: linear-gradient(135deg, #30363d, #161b22); }
  .gm { background: linear-gradient(135deg, #ea4335, #b3261e); }
  .rd { background: linear-gradient(135deg, #ff5a1f, #d63a00); }
  .x { background: linear-gradient(135deg, #262b36, #0d0f14); }
  .tw { background: linear-gradient(135deg, #9146ff, #5c2bb8); }

  footer {
    margin-top: 26px;
    color: var(--muted);
    font-size: 12.3px;
    line-height: 1.7;
  }
  kbd {
    display: inline-block;
    font-family: "Consolas", "Cascadia Mono", monospace;
    font-size: 11px;
    color: var(--text);
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid var(--border);
    border-bottom-color: rgba(255, 255, 255, 0.16);
    border-radius: 6px;
    padding: 1px 7px;
    margin: 0 2px;
  }
  @media (max-width: 680px) {
    .grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .shield-bar .sep { display: none; }
  }
</style>
</head>
<body>
<main>
  <div class="brand">
    <div class="mark" aria-hidden="true">
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none">
        <path d="M12 2.6l8 3v5.6c0 5-3.4 8.9-8 10.2-4.6-1.3-8-5.2-8-10.2V5.6l8-3z" fill="#fff"/>
        <path d="M8.2 12.1l2.6 2.6 5-5.4" stroke="#3a2230" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>
    </div>
    <div class="wordmark">chrust<span>.</span></div>
    <div class="ver">v{{VERSION}}</div>
  </div>

  <h1 class="hero">Navega rápido, <em>sin ruido.</em></h1>
  <p class="sub">Un navegador nativo en Rust con motor Chromium real y protección integrada frente a anuncios, rastreadores y cookies.</p>

  <form action="https://www.google.com/search" method="get" autocomplete="off">
    <svg width="19" height="19" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <circle cx="11" cy="11" r="6.5" stroke="currentColor" stroke-width="2"/>
      <path d="M16 16l4.2 4.2" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
    </svg>
    <input type="search" name="q" placeholder="Busca en Google o escribe una dirección…" autofocus aria-label="Buscar">
    <button type="submit">Buscar</button>
  </form>

  <div class="shield-bar">
    <span class="item"><span class="pulse"></span> Chrust Shield activo</span>
    <span class="sep"></span>
    <span class="item">Anuncios y rastreadores bloqueados</span>
    <span class="sep"></span>
    <span class="item">Cookies rechazadas automáticamente</span>
  </div>

  <nav class="grid">
    <a class="card" href="https://www.google.com"><span class="icon g">G</span> Google</a>
    <a class="card" href="https://www.youtube.com"><span class="icon yt">▶</span> YouTube</a>
    <a class="card" href="https://es.wikipedia.org"><span class="icon wk">W</span> Wikipedia</a>
    <a class="card" href="https://github.com"><span class="icon gh">⌘</span> GitHub</a>
    <a class="card" href="https://mail.google.com"><span class="icon gm">M</span> Gmail</a>
    <a class="card" href="https://www.reddit.com"><span class="icon rd">R</span> Reddit</a>
    <a class="card" href="https://x.com"><span class="icon x">X</span> X / Twitter</a>
    <a class="card" href="https://www.twitch.tv"><span class="icon tw">T</span> Twitch</a>
  </nav>

  <footer>
    Escribe una dirección o dominio en la barra superior y pulsa <kbd>Enter</kbd> · o busca directamente aquí arriba.
  </footer>
</main>
</body>
</html>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pagina_de_inicio_ensena_la_version() {
        let html = start_page_html(SearchEngine::Google);
        assert!(html.contains(&format!("v{}", crate::VERSION)));
        assert!(!html.contains("{{VERSION}}"));
    }
}

//! Chrust Shield: motor de bloqueo de anuncios y rastreadores escrito en Rust,
//! con una sintaxis de filtros compatible con uBlock Origin / Adblock Plus.
//!
//! - Filtros de red: `||dominio^`, `||dominio/ruta`, comodines `*`, separador `^`,
//!   anclas `|`, excepciones `@@`, y opciones `$third-party`, `$domain=`,
//!   `$script`, `$image`, `$xmlhttprequest`, etc.
//! - Filtros cosméticos: `##selector` y `dominio##selector` (se inyectan como CSS).
//! - Scriptlet de YouTube para saltar anuncios sin romper la reproducción.

use std::collections::HashMap;

/// Lista de filtros incluida en el binario.
pub const DEFAULT_FILTERS: &str = include_str!("../filters/chrust-shield.txt");

/// Sitios donde se ejecuta el scriptlet que salta los anuncios de YouTube.
const YOUTUBE_HOSTS: &[&str] = &["youtube.com", "youtube-nocookie.com", "youtu.be"];

/// Tipo de recurso que WebView2 está solicitando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// Documento principal o iframe.
    Document,
    Stylesheet,
    Image,
    Media,
    Font,
    Script,
    /// XHR y fetch.
    Xhr,
    WebSocket,
    Ping,
    Other,
}

#[derive(Debug, Clone, Default)]
struct RuleOptions {
    /// `Some(true)` = solo third-party, `Some(false)` = solo first-party.
    third_party: Option<bool>,
    domains_include: Vec<String>,
    domains_exclude: Vec<String>,
    types: Vec<ResourceKind>,
}

#[derive(Debug, Clone)]
struct HostRule {
    exception: bool,
    options: RuleOptions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Lit(Vec<u8>),
    Star,
    Sep,
}

#[derive(Debug, Clone)]
struct PatternRule {
    tokens: Vec<Token>,
    host_anchored: bool,
    start_anchored: bool,
    end_anchored: bool,
    exception: bool,
    options: RuleOptions,
}

/// Resumen de lo cargado (para mostrar en la interfaz).
#[derive(Debug, Clone, Copy, Default)]
pub struct BlockerStats {
    pub network_rules: usize,
    pub cosmetic_rules: usize,
}

/// Motor de filtrado ya compilado. Es inmutable y seguro de compartir entre hilos.
pub struct Blocker {
    host_rules: HashMap<String, Vec<HostRule>>,
    generic_rules: Vec<PatternRule>,
    /// Script de inicialización (CSS cosmético + scriptlet de YouTube) que se
    /// inyecta en cada documento mediante WebView2.
    pub init_script: String,
    pub stats: BlockerStats,
}

impl Blocker {
    /// Compila la lista de filtros incluida en el navegador.
    pub fn with_default_rules() -> Self {
        Self::from_rules(DEFAULT_FILTERS)
    }

    /// Compila una lista de filtros en texto (formato uBlock Origin / ABP).
    pub fn from_rules(text: &str) -> Self {
        let mut host_rules: HashMap<String, Vec<HostRule>> = HashMap::new();
        let mut generic_rules: Vec<PatternRule> = Vec::new();
        let mut generic_selectors: Vec<String> = Vec::new();
        let mut domain_selectors: Vec<(Vec<String>, Vec<String>)> = Vec::new();
        let mut network_rule_count = 0usize;

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
                continue;
            }

            // Filtros cosméticos: `##selector` o `dominio,dominio##selector`.
            if let Some(idx) = line.find("##") {
                let left = &line[..idx];
                let selector = line[idx + 2..].trim();
                if selector.is_empty() || selector.contains('{') || selector.contains('}') {
                    continue;
                }
                if left.trim().is_empty() {
                    generic_selectors.push(selector.to_string());
                } else {
                    let domains: Vec<String> = left
                        .split(',')
                        .map(|d| d.trim().to_ascii_lowercase())
                        .filter(|d| !d.is_empty())
                        .collect();
                    // Los dominios con `~` (excepción) o selectores procedimentales
                    // no se soportan: se ignoran para no ocultar de más.
                    if domains.is_empty()
                        || domains
                            .iter()
                            .any(|d| d.starts_with('~') || d.contains(char::is_whitespace))
                    {
                        continue;
                    }
                    if let Some((_, selectors)) =
                        domain_selectors.iter_mut().find(|(d, _)| *d == domains)
                    {
                        selectors.push(selector.to_string());
                    } else {
                        domain_selectors.push((domains, vec![selector.to_string()]));
                    }
                }
                continue;
            }

            // Comentarios u otras variantes cosméticas no soportadas.
            if line.starts_with('#')
                || line.contains("#@#")
                || line.contains("#?#")
                || line.contains("#$#")
                || line.contains("#%#")
            {
                continue;
            }

            // ----- Filtro de red -----
            let (exception, rest) = match line.strip_prefix("@@") {
                Some(r) => (true, r),
                None => (false, line),
            };
            let (pattern, opts_raw) = match rest.find('$') {
                Some(i) => (&rest[..i], Some(&rest[i + 1..])),
                None => (rest, None),
            };
            let pattern = pattern.trim();
            if pattern.is_empty() {
                continue;
            }
            let options = match opts_raw {
                Some(raw) => match parse_options(raw) {
                    Some(o) => o,
                    // Opción desconocida: descartamos la regla para no bloquear de más.
                    None => continue,
                },
                None => RuleOptions::default(),
            };

            let (host_anchored, start_anchored, end_anchored, core) = split_anchors(pattern);
            let lowered = core.to_ascii_lowercase();
            if lowered.is_empty() {
                continue;
            }

            // Regla de solo dominio (`||dominio^` o `||dominio`): índice hash rápido.
            if host_anchored && !end_anchored {
                let host = lowered.strip_suffix('^').unwrap_or(&lowered);
                let looks_like_host = !host.is_empty()
                    && !host.starts_with('.')
                    && !host.ends_with('.')
                    && !host.contains("..")
                    && host
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
                if looks_like_host {
                    host_rules.entry(host.to_string()).or_default().push(HostRule {
                        exception,
                        options: options.clone(),
                    });
                    network_rule_count += 1;
                    continue;
                }
            }

            let tokens = compile_tokens(&lowered);
            if tokens.is_empty() {
                continue;
            }
            generic_rules.push(PatternRule {
                tokens,
                host_anchored,
                start_anchored,
                end_anchored,
                exception,
                options,
            });
            network_rule_count += 1;
        }

        let host_rule_count: usize = host_rules.values().map(Vec::len).sum();
        let cosmetic_count = generic_selectors.len()
            + domain_selectors
                .iter()
                .map(|(_, selectors)| selectors.len())
                .sum::<usize>();

        let init_script = build_init_script(&generic_selectors, &domain_selectors);

        Blocker {
            host_rules,
            generic_rules,
            init_script,
            stats: BlockerStats {
                network_rules: network_rule_count + host_rule_count,
                cosmetic_rules: cosmetic_count,
            },
        }
    }

    /// Decide si una petición debe bloquearse.
    ///
    /// - `url`: URL absoluta de la petición.
    /// - `document_url`: URL del documento que la origina (Referer o página actual).
    /// - `kind`: tipo de recurso.
    pub fn should_block(&self, url: &str, document_url: &str, kind: ResourceKind) -> bool {
        let lower = url.to_ascii_lowercase();
        if !(lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("ws://")
            || lower.starts_with("wss://"))
        {
            return false;
        }
        let Some(req_host) = host_of_url(&lower) else {
            return false;
        };
        let doc_host = host_of_url(&document_url.to_ascii_lowercase()).unwrap_or_default();
        let third_party = if doc_host.is_empty() {
            true
        } else {
            site_key(&req_host) != site_key(&doc_host)
        };

        let mut blocked = false;
        let mut allowed = false;

        // Reglas indexadas por dominio (incluidas las excepciones).
        for suffix in host_suffixes(&req_host) {
            if let Some(rules) = self.host_rules.get(suffix) {
                for rule in rules {
                    if options_match(&rule.options, &doc_host, third_party, kind) {
                        if rule.exception {
                            allowed = true;
                        } else {
                            blocked = true;
                        }
                    }
                }
            }
        }

        // Reglas con ruta, comodines o subcadena.
        for rule in &self.generic_rules {
            if pattern_matches(rule, &lower)
                && options_match(&rule.options, &doc_host, third_party, kind)
            {
                if rule.exception {
                    allowed = true;
                } else {
                    blocked = true;
                }
            }
        }

        blocked && !allowed
    }
}

// ---------------------------------------------------------------------------
// Parseo
// ---------------------------------------------------------------------------

fn parse_options(raw: &str) -> Option<RuleOptions> {
    let mut opts = RuleOptions::default();
    for part in raw.split(',') {
        let part = part.trim().to_ascii_lowercase();
        if part.is_empty() {
            continue;
        }
        if let Some(rest) = part.strip_prefix("domain=") {
            for domain in rest.split('|') {
                let domain = domain.trim().trim_start_matches('.').trim_end_matches('.');
                if domain.is_empty() {
                    continue;
                }
                if let Some(excluded) = domain.strip_prefix('~') {
                    if !excluded.is_empty() {
                        opts.domains_exclude.push(excluded.to_string());
                    }
                } else {
                    opts.domains_include.push(domain.to_string());
                }
            }
            continue;
        }
        match part.as_str() {
            "third-party" | "3p" => opts.third_party = Some(true),
            "~third-party" | "first-party" | "1p" => opts.third_party = Some(false),
            "script" => push_type(&mut opts.types, ResourceKind::Script),
            "image" => push_type(&mut opts.types, ResourceKind::Image),
            "stylesheet" | "css" => push_type(&mut opts.types, ResourceKind::Stylesheet),
            "xmlhttprequest" | "xhr" | "fetch" => push_type(&mut opts.types, ResourceKind::Xhr),
            "document" | "doc" => push_type(&mut opts.types, ResourceKind::Document),
            "media" => push_type(&mut opts.types, ResourceKind::Media),
            "font" => push_type(&mut opts.types, ResourceKind::Font),
            "websocket" => push_type(&mut opts.types, ResourceKind::WebSocket),
            "ping" => push_type(&mut opts.types, ResourceKind::Ping),
            "other" => push_type(&mut opts.types, ResourceKind::Other),
            // No cambian el emparejamiento de nuestra lista.
            "important" | "all" => {}
            // Cualquier otra opción (csp=, redirect=, badfilter, match-case,
            // negaciones de tipo, etc.) no está soportada: se descarta la regla.
            _ => return None,
        }
    }
    Some(opts)
}

fn push_type(types: &mut Vec<ResourceKind>, kind: ResourceKind) {
    if !types.contains(&kind) {
        types.push(kind);
    }
}

fn split_anchors(pattern: &str) -> (bool, bool, bool, &str) {
    let mut rest = pattern;
    let mut host_anchored = false;
    let mut start_anchored = false;
    let mut end_anchored = false;
    if let Some(r) = rest.strip_prefix("||") {
        host_anchored = true;
        rest = r;
    } else if let Some(r) = rest.strip_prefix('|') {
        start_anchored = true;
        rest = r;
    }
    if let Some(r) = rest.strip_suffix('|') {
        end_anchored = true;
        rest = r;
    }
    (host_anchored, start_anchored, end_anchored, rest)
}

fn compile_tokens(pattern: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut lit: Vec<u8> = Vec::new();
    let flush = |lit: &mut Vec<u8>, tokens: &mut Vec<Token>| {
        if !lit.is_empty() {
            tokens.push(Token::Lit(std::mem::take(lit)));
        }
    };
    for &b in pattern.as_bytes() {
        match b {
            b'*' => {
                flush(&mut lit, &mut tokens);
                if tokens.last() != Some(&Token::Star) {
                    tokens.push(Token::Star);
                }
            }
            b'^' => {
                flush(&mut lit, &mut tokens);
                tokens.push(Token::Sep);
            }
            _ => lit.push(b),
        }
    }
    flush(&mut lit, &mut tokens);
    tokens
}

// ---------------------------------------------------------------------------
// Emparejamiento
// ---------------------------------------------------------------------------

fn is_separator(b: u8) -> bool {
    !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b'%')
}

/// Devuelve el host (en minúsculas) de una URL ya pasada a minúsculas.
fn host_of_url(url: &str) -> Option<String> {
    let scheme_end = url.find("://")? + 3;
    let rest = &url[scheme_end..];
    let end = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    let mut authority = &rest[..end];
    if let Some(at) = authority.rfind('@') {
        authority = &authority[at + 1..];
    }
    let host = if authority.starts_with('[') {
        match authority.find(']') {
            Some(i) => &authority[..=i],
            None => authority,
        }
    } else {
        match authority.rfind(':') {
            Some(i) => &authority[..i],
            None => authority,
        }
    };
    let host = host.trim_end_matches('.');
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

/// Dominio "registrable" aproximado: `www.a.example.co.uk` -> `example.co.uk`.
fn site_key(host: &str) -> String {
    if host.starts_with('[') || host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return host.to_string();
    }
    const TWO_LEVEL: &[&str] = &[
        "co.uk", "org.uk", "ac.uk", "gov.uk", "me.uk", "com.au", "net.au", "org.au", "co.nz",
        "com.br", "com.mx", "com.ar", "com.co", "com.pe", "com.ve", "com.es", "org.es", "gob.es",
        "edu.es", "co.jp", "ne.jp", "or.jp", "com.cn", "com.tw", "com.hk", "co.kr", "co.in",
        "com.tr", "com.pl", "com.ua", "com.ru", "co.za", "com.sg", "com.my", "com.ph", "com.vn",
        "co.id", "co.th", "com.pk", "com.eg", "com.sa", "com.ng", "co.ke", "com.gr", "com.pt",
    ];
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() <= 2 {
        return host.to_string();
    }
    let last_two = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    if TWO_LEVEL.contains(&last_two.as_str()) && labels.len() >= 3 {
        format!("{}.{}", labels[labels.len() - 3], last_two)
    } else {
        last_two
    }
}

fn host_suffixes(host: &str) -> Vec<&str> {
    let mut out = Vec::new();
    if host.is_empty() {
        return out;
    }
    out.push(host);
    for (i, b) in host.bytes().enumerate() {
        if b == b'.' && i + 1 < host.len() {
            out.push(&host[i + 1..]);
        }
    }
    out
}

fn domain_matches(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    host.len() > domain.len()
        && host.ends_with(domain)
        && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
}

fn options_match(
    options: &RuleOptions,
    doc_host: &str,
    third_party: bool,
    kind: ResourceKind,
) -> bool {
    if !options.types.is_empty() && !options.types.contains(&kind) {
        return false;
    }
    if let Some(expected_third_party) = options.third_party {
        if expected_third_party != third_party {
            return false;
        }
    }
    if !options.domains_exclude.is_empty()
        && options
            .domains_exclude
            .iter()
            .any(|d| domain_matches(doc_host, d))
    {
        return false;
    }
    if !options.domains_include.is_empty()
        && !options
            .domains_include
            .iter()
            .any(|d| domain_matches(doc_host, d))
    {
        return false;
    }
    true
}

fn match_tokens(
    tokens: &[Token],
    text: &[u8],
    start_token: usize,
    start_pos: usize,
    end_anchored: bool,
) -> bool {
    let mut ti = start_token;
    let mut pos = start_pos;
    while ti < tokens.len() {
        match &tokens[ti] {
            Token::Lit(lit) => {
                if pos + lit.len() > text.len() || &text[pos..pos + lit.len()] != lit.as_slice()
                {
                    return false;
                }
                pos += lit.len();
                ti += 1;
            }
            Token::Sep => {
                // `^` empareja un separador o el final de la URL.
                if pos >= text.len() {
                    ti += 1;
                } else if is_separator(text[pos]) {
                    pos += 1;
                    ti += 1;
                } else {
                    return false;
                }
            }
            Token::Star => {
                if ti + 1 == tokens.len() {
                    // Un `*` final consume el resto de la URL.
                    return true;
                }
                for candidate in pos..=text.len() {
                    if match_tokens(tokens, text, ti + 1, candidate, end_anchored) {
                        return true;
                    }
                }
                return false;
            }
        }
    }
    !end_anchored || pos == text.len()
}

fn pattern_matches(rule: &PatternRule, text: &str) -> bool {
    let text = text.as_bytes();
    if rule.host_anchored {
        let Some(scheme) = text.windows(3).position(|w| w == b"://") else {
            return false;
        };
        let host_start = scheme + 3;
        let host_end = text[host_start..]
            .iter()
            .position(|&b| b == b'/' || b == b'?' || b == b'#')
            .map(|i| host_start + i)
            .unwrap_or(text.len());
        if match_tokens(&rule.tokens, text, 0, host_start, rule.end_anchored) {
            return true;
        }
        for i in host_start..host_end {
            if text[i] == b'.' && match_tokens(&rule.tokens, text, 0, i + 1, rule.end_anchored) {
                return true;
            }
        }
        false
    } else if rule.start_anchored {
        match_tokens(&rule.tokens, text, 0, 0, rule.end_anchored)
    } else {
        match rule.tokens.first() {
            Some(Token::Lit(first)) => {
                let mut from = 0usize;
                while from + first.len() <= text.len() {
                    let Some(rel) = text[from..]
                        .windows(first.len())
                        .position(|w| w == first.as_slice())
                    else {
                        break;
                    };
                    let position = from + rel;
                    if match_tokens(&rule.tokens, text, 0, position, rule.end_anchored) {
                        return true;
                    }
                    from = position + 1;
                }
                false
            }
            _ => {
                for position in 0..=text.len() {
                    if match_tokens(&rule.tokens, text, 0, position, rule.end_anchored) {
                        return true;
                    }
                }
                false
            }
        }
    }
}

// ---------------------------------------------------------------------------
// CSS cosmético + scriptlet de YouTube
// ---------------------------------------------------------------------------

fn css_for_selectors(selectors: &[String]) -> String {
    let mut css = String::new();
    for selector in selectors {
        css.push_str(selector);
        css.push_str(" { display: none !important; }\n");
    }
    css
}

/// Escapa un texto como literal de cadena de JavaScript (comillas dobles).
fn js_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Funciones auxiliares comunes del script de inicialización.
const JS_HELPERS: &str = r#"
  function matches(domains) {
    for (var i = 0; i < domains.length; i++) {
      var d = domains[i];
      if (host === d || host.slice(-(d.length + 1)) === '.' + d) return true;
    }
    return false;
  }
  var __chrustPendingInject = [];
  function __chrustFlushInject() {
    var pending = __chrustPendingInject;
    __chrustPendingInject = [];
    for (var i = 0; i < pending.length; i++) {
      try { pending[i](); } catch (e) {}
    }
  }
  function inject(css, id) {
    if (!css) return;
    var add = function () {
      try {
        if (document.getElementById(id)) return;
        var parent = document.head || document.documentElement;
        if (!parent) return;
        var style = document.createElement('style');
        style.id = id;
        style.setAttribute('data-chrust-shield', '1');
        style.textContent = css;
        parent.appendChild(style);
      } catch (e) {}
    };
    if (document.documentElement) {
      add();
    } else {
      __chrustPendingInject.push(add);
      if (!window.__chrustFlushBound) {
        window.__chrustFlushBound = true;
        document.addEventListener('DOMContentLoaded', __chrustFlushInject, { once: true });
      }
    }
  }
"#;

/// Scriptlet de YouTube: salta los anuncios del reproductor sin bloquear sus
/// peticiones de red (así YouTube no muestra el muro antiadblock).
const YOUTUBE_SCRIPTLET_JS: &str = r#"
  function chrustShieldYoutube() {
    var mutedVideos = typeof WeakSet === 'function' ? new WeakSet() : null;
    var mutedFallback = [];
    function wasMutedByUs(video) {
      return mutedVideos ? mutedVideos.has(video) : mutedFallback.indexOf(video) !== -1;
    }
    function markMutedByUs(video) {
      if (mutedVideos) mutedVideos.add(video); else mutedFallback.push(video);
    }
    function clearMutedByUs(video) {
      if (mutedVideos) mutedVideos.delete(video); else {
        var i = mutedFallback.indexOf(video);
        if (i !== -1) mutedFallback.splice(i, 1);
      }
    }
    function tick() {
      try {
        var players = document.querySelectorAll('.html5-video-player');
        for (var p = 0; p < players.length; p++) {
          var player = players[p];
          var adShowing = player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting');
          var video = player.querySelector('video');
          if (adShowing) {
            if (video) {
              if (!video.muted) { video.muted = true; markMutedByUs(video); }
              try {
                if (isFinite(video.duration) && video.duration > 0.5 && video.currentTime < video.duration - 0.1) {
                  video.currentTime = Math.max(video.currentTime, video.duration - 0.05);
                }
              } catch (e) {}
            }
            var skips = player.querySelectorAll('.ytp-ad-skip-button, .ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button-modern, .ytp-ad-skip-button-slot button, .ytp-ad-skip-button-container button, button[class*="skip-ad"], button[class*="ad-skip"]');
            for (var i = 0; i < skips.length; i++) { try { skips[i].click(); } catch (e) {} }
            var overlay = document.querySelector('.ytp-ad-overlay-close-button, .ytp-ad-overlay-close-container, .ytp-ad-image-overlay .close-button, .ytp-ad-overlay-slot .close-button');
            if (overlay) { try { overlay.click(); } catch (e) {} }
          } else if (video && wasMutedByUs(video)) {
            try { video.muted = false; } catch (e) {}
            clearMutedByUs(video);
          }
        }
      } catch (e) {}
    }
    setInterval(tick, 250);
    tick();
    document.addEventListener('DOMContentLoaded', tick, { once: true });
  }
"#;

/// Auto-rechazo de cookies: pulsa "Rechazar todo" / "Solo necesarias" en los
/// banners de cookies (OneTrust, Cookiebot, Didomi, Usercentrics, Quantcast,
/// Complianz, CookieYes, Osano, Google, etc.) y nunca acepta.
const COOKIE_SCRIPT_JS: &str = r##"
  function chrustShieldCookies() {
    if (!/^(https?|file):$/.test(location.protocol)) return;
    var norm = function (s) {
      s = String(s == null ? '' : s);
      try { s = s.normalize('NFD').replace(/[\u0300-\u036f]/g, ''); } catch (e) {}
      return s.replace(/[\u200B-\u200D\uFEFF]/g, '').replace(/\s+/g, ' ').trim().toLowerCase();
    };
    var toSet = function (list) {
      var set = Object.create(null);
      for (var i = 0; i < list.length; i++) set[norm(list[i])] = true;
      return set;
    };
    var STRONG_SET = toSet([
      'reject all', 'reject all cookies', 'reject all optional cookies', 'reject cookies',
      'reject all optional', 'decline all', 'decline all cookies', 'decline optional cookies',
      'deny all', 'deny all cookies', 'refuse all cookies', 'refuse all',
      'reject and close', 'reject & close', 'reject all and close',
      'rechazar todo', 'rechazar todas', 'rechazar todas las cookies', 'rechazar cookies',
      'rechazar todo y cerrar', 'rechazar y cerrar', 'denegar todo', 'denegar todas',
      'no aceptar cookies', 'no aceptar todas',
      'tout refuser', 'tout rejeter', 'refuser tous les cookies', 'refuser tout', 'refuser tous',
      'tout refuser et fermer',
      'alle ablehnen', 'alle cookies ablehnen', 'alles ablehnen', 'alle optionalen cookies ablehnen',
      'rifiuta tutto', 'rifiuta tutti', 'rifiuta tutti i cookie', 'rifiuta tutti i cookies',
      'rejeitar tudo', 'rejeitar todos', 'rejeitar todos os cookies', 'recusar tudo', 'recusar todos',
      'weiger alles', 'alles weigeren', 'alles afwijzen', 'weiger alle cookies',
      'avvisa alla', 'avvisa alla kakor', 'avvisa alla cookies', 'avvisa allt',
      'rebutjar-ho tot', 'rebutjar tot', 'rebutja-ho tot', 'rebutjar-les totes', 'rebutjar totes',
      'odrzuc wszystkie', 'odrzuc wszystkie cookies', 'rezygnuj ze wszystkich',
      'hylkaa kaikki', 'hylkaa kaikki evasteet', 'afvis alle', 'afvis alle cookies'
    ]);
    var WEAK_SET = toSet([
      'reject', 'decline', 'deny', 'refuse', 'disagree', 'i disagree', 'rechazar', 'denegar', 'rechaza',
      'refuser', 'ablehnen', 'rifiuta', 'rejeitar', 'recusar', 'weigeren', 'weiger', 'avvisa',
      'rebutjar', 'odrzuc', 'hylkaa', 'afvis',
      'only necessary', 'only essential', 'only strictly necessary', 'essential only',
      'strictly necessary', 'necessary only', 'necessary cookies only', 'use necessary cookies only',
      'use only necessary', 'save only necessary', 'continue with necessary',
      'accept only necessary', 'accept necessary only', 'only required', 'required only',
      'required cookies only', 'essential cookies only',
      'solo necesarias', 'solo necesarios', 'solo las necesarias', 'solo lo necesario',
      'solo cookies necesarias', 'solo esenciales', 'usar solo lo necesario',
      'utilizar solo las necesarias', 'continuar solo con las necesarias',
      'solo las imprescindibles', 'solo cookies tecnicas',
      'aceptar solo las necesarias', 'aceptar solo necesarias',
      'uniquement necessaires', 'uniquement les necessaires', 'continuer sans accepter',
      'poursuivre sans accepter',
      'nur notwendige', 'nur notwendige cookies', 'nur essenzielle', 'nur erforderliche',
      'nur erforderliche cookies', 'weiter ohne zustimmung',
      'solo necessari', 'solo i necessari', 'solo essenziali', 'solo cookie necessari',
      'continua senza accettare',
      'apenas necessarios', 'somente necessarios', 'apenas o necessario',
      'apenas cookies necessarios', 'continuar sem aceitar',
      'alleen noodzakelijk', 'alleen noodzakelijke', 'alleen functioneel',
      'alleen strikt noodzakelijke', 'doorgaan zonder te accepteren',
      'endast nodvandiga', 'bara nodvandiga', 'endast nodvandiga kakor',
      'kun nodvendige', 'kun strengt nodvendige', 'fortsaet uden at acceptere',
      'vain valttamattomat', 'vain valttamattomat evasteet',
      'continuar sin aceptar', 'continuar sin aceptar cookies', 'seguir sin aceptar',
      'continuar sin consentir', 'sigue sin aceptar', 'no, gracias',
      'continue without accepting', 'continue without accepting cookies',
      'continue without agreeing', 'continue without consent', 'no thanks', 'no, thanks',
      'do not sell my personal information', 'do not sell my info',
      'do not sell or share my personal information', 'do not sell',
      'no vender mi informacion', 'no vender mi informacion personal',
      'no compartir mi informacion', 'no vender ni compartir mi informacion'
    ]);
    // Un contenedor solo cuenta como aviso de cookies si las menciona: palabras
    // como "privacidad" o "partners" aparecen en diálogos que no tienen nada que ver.
    var COOKIE_WORDS = ['cookie', 'kakor', 'evaste', 'galleta', 'ciasteczk', 'informasjonskapsler'];
    var MAX_BANNER_TEXT = 5000;
    var DIRECT = [
      '#onetrust-reject-all-handler',
      '#CybotCookiebotDialogBodyButtonDecline',
      '#CybotCookiebotDialogBodyLevelButtonLevelOptinDeclineAll',
      '#didomi-notice-disagree-button',
      '.didomi-continue-without-agreeing',
      'button[data-testid="uc-deny-all-button"]',
      'button[data-testid="uc-essential-only-button"]',
      '[data-testid="uc-deny-all-button"]',
      '[data-testid="uc-essential-only-button"]',
      '#truste-consent-required',
      '.truste-consent-required',
      '.cli_action_button[data-cli_action="reject"]',
      '[data-cli_action="reject"]',
      '.cmplz-deny'
    ];
    var KNOWN = '#onetrust-banner-sdk, #onetrust-pc-sdk, #onetrust-consent-sdk, #CybotCookiebotDialog, #didomi-popup, #didomi-notice, .didomi-popup-container, #usercentrics-root, #qc-cmp2-container, #qc-cmp2-ui, #truste-consent-track, .truste_overlay, .truste-box, #fc-consent-root, .fc-consent-root, [id^="sp_message_container"], #cookie-notice, .cookie-notice, .cookie-banner, .cookie-consent, .cookie-consent-banner, .cookie-consent-modal, .cookies-banner, .cookies-popup, .cookie-popup, .cookie-law-info-bar, .cli-modal, #cookie-law-info-bar, .cc-window, .cc-banner, #cookiescript_injected, #cookiescript_injected_wrapper, .cmplz-cookiebanner, .cmp-container, #cmpbox, #cmpbox2, .cmpbox, .borlabs-cookie, #BorlabsCookieBox, .iubenda-cs-container, #iubenda-cs-banner, #axeptio_overlay, .axeptio_mount, #tarteaucitronRoot, .pd-cookie-banner, .osano-cm-window, .osano-cm-dialog, #cky-consent, .cky-consent-container, #hs-eu-cookie-confirmation, .termsfeed-com---nb, .evidon-banner, .evidon-consent, #__teads_cmp, #teads-consent, .snigel-cmp-framework';
    var GENERIC = '[id*="cookie-banner" i], [id*="cookie-consent" i], [id*="cookie-notice" i], [id*="cookieconsent" i], [class*="cookie-banner" i], [class*="cookie-consent" i], [class*="cookie-notice" i], [class*="cookieconsent" i], [class*="cookies-banner" i], [class*="consent-banner" i], [class*="consent-modal" i], [class*="cookie-modal" i], [class*="cookie-popup" i], [class*="cookies-popup" i], [id*="consent-banner" i], [id*="consent-modal" i], [class*="cmp-banner" i], [class*="cmp-modal" i], [aria-label*="cookie" i], [aria-label*="consent" i], [role="dialog"], [role="alertdialog"], [aria-modal="true"]';
    var CONTAINERS = KNOWN + ', ' + GENERIC;

    var handled = typeof WeakSet === 'function' ? new WeakSet() : null;
    var handledButtons = typeof WeakSet === 'function' ? new WeakSet() : null;
    var handledFallback = [];
    var running = false;

    function safeQA(root, sel) {
      try { return root.querySelectorAll(sel); } catch (e) { return []; }
    }
    function looksLikeCookieText(node) {
      var t = node.innerText || node.textContent || '';
      if (node.shadowRoot) t += ' ' + (node.shadowRoot.textContent || '');
      t = norm(t);
      if (t.length > MAX_BANNER_TEXT) return false;
      for (var i = 0; i < COOKIE_WORDS.length; i++) {
        if (t.indexOf(COOKIE_WORDS[i]) !== -1) return true;
      }
      return false;
    }
    function isPageRoot(node) {
      var doc = node.ownerDocument;
      return !!doc && (node === doc.body || node === doc.documentElement);
    }
    // ¿El botón está dentro de un aviso de cookies? Sin esto, un "Rechazar todo"
    // de cualquier aplicación se pulsaría solo.
    function inCookieBanner(el) {
      var node = el;
      for (var depth = 0; depth < 16 && node && node.nodeType === 1; depth++) {
        if (isPageRoot(node)) break;
        try {
          if (node.matches(KNOWN)) return true;
          var cs = window.getComputedStyle(node);
          var overlay = node.matches(GENERIC) || (cs && (cs.position === 'fixed' || cs.position === 'sticky'));
          if (overlay && looksLikeCookieText(node)) return true;
        } catch (e) {}
        node = parentOf(node);
      }
      // Los gestores de consentimiento en iframe usan el propio body como aviso.
      try {
        var doc = el.ownerDocument;
        if (doc.defaultView !== window.top) return looksLikeCookieText(doc.body);
      } catch (e) {}
      return false;
    }
    function isVisible(el) {
      if (!el || el.nodeType !== 1) return false;
      try {
        var r = el.getBoundingClientRect();
        if (r.width < 2 || r.height < 2) return false;
        var cs = window.getComputedStyle(el);
        if (!cs) return false;
        if (cs.display === 'none' || cs.visibility === 'hidden' || cs.visibility === 'collapse') return false;
        if (parseFloat(cs.opacity || '1') === 0) return false;
      } catch (e) { return false; }
      return true;
    }
    function btnText(el) {
      if (!el) return '';
      var t = '';
      try {
        if (el.tagName === 'INPUT') t = el.value || el.getAttribute('aria-label') || '';
        else t = el.innerText != null ? el.innerText : (el.textContent || '');
        if (!t) t = el.getAttribute('aria-label') || el.getAttribute('title') || '';
      } catch (e) {}
      return norm(t);
    }
    var TRIM_PUNCT = /^[\s\u2190-\u21ff\u25a0-\u25ff\u2022\u00b7\u00bb\u00ab\u203a\u2039<>\-\u2013\u2014()\[\]{}.,:;!\u00a1?\u00bf"'“”‘’]+|[\s\u2190-\u21ff\u25a0-\u25ff\u2022\u00b7\u00bb\u00ab\u203a\u2039<>\-\u2013\u2014()\[\]{}.,:;!\u00a1?\u00bf"'“”‘’]+$/g;
    function matchText(t) {
      if (!t) return 0;
      if (STRONG_SET[t]) return 3;
      var cleaned = t.replace(TRIM_PUNCT, '');
      if (STRONG_SET[cleaned]) return 3;
      if (WEAK_SET[t] || WEAK_SET[cleaned]) return 1;
      return 0;
    }
    function parentOf(node) {
      if (!node) return null;
      if (node.parentElement) return node.parentElement;
      try {
        var root = node.getRootNode && node.getRootNode();
        if (root && root.host) return root.host;
      } catch (e) {}
      return null;
    }
    function rootsFor(doc) {
      var roots = [doc];
      var hosts = safeQA(doc, '#usercentrics-root, [id*="usercentrics" i], #didomi-host, [id*="cookie" i], [class*="cookie" i], [id*="consent" i], [class*="consent" i], [id*="cmp" i], [class*="cmp" i], .osano-cm-window, #tarteaucitronRoot');
      for (var i = 0; i < hosts.length && i < 40; i++) {
        try {
          if (hosts[i].shadowRoot && roots.indexOf(hosts[i].shadowRoot) === -1) roots.push(hosts[i].shadowRoot);
        } catch (e) {}
      }
      return roots;
    }
    function bannerRootFor(el) {
      try {
        var rootNode = el.getRootNode && el.getRootNode();
        if (rootNode && rootNode.host) {
          var hostEl = rootNode.host;
          if (hostEl && hostEl !== document.body && hostEl !== document.documentElement) return hostEl;
        }
      } catch (e) {}
      var node = el, fallback = null;
      for (var depth = 0; depth < 16 && node && node.nodeType === 1; depth++) {
        if (node === document.body || node === document.documentElement) break;
        try {
          if (node.matches && node.matches(KNOWN)) return node;
          var cs = window.getComputedStyle(node);
          if (cs && (cs.position === 'fixed' || cs.position === 'sticky')) fallback = fallback || node;
          if (node.getAttribute && (node.getAttribute('role') === 'dialog' || node.getAttribute('role') === 'alertdialog')) fallback = fallback || node;
        } catch (e) {}
        node = parentOf(node);
      }
      if (!fallback) {
        var p = parentOf(el);
        if (p && p !== document.body && p !== document.documentElement) fallback = p;
      }
      return fallback;
    }
    function reportCookieRejected() {
      try {
        if (window.chrome && window.chrome.webview && window.chrome.webview.postMessage) {
          window.chrome.webview.postMessage('chrust-shield:cookie');
        } else if (window.ipc && window.ipc.postMessage) {
          window.ipc.postMessage('chrust-shield:cookie');
        }
      } catch (e) {}
    }
    function hideLater(root) {
      var delays = [900, 1900];
      for (var i = 0; i < delays.length; i++) {
        (function (delay) {
          setTimeout(function () {
            try {
              if (root && root.isConnected && isVisible(root)) {
                root.style.setProperty('display', 'none', 'important');
                try {
                  var h = document.documentElement, b = document.body;
                  if (h && h.style && h.style.overflow === 'hidden') h.style.overflow = '';
                  if (b && b.style && b.style.overflow === 'hidden') b.style.overflow = '';
                } catch (e) {}
              }
            } catch (e) {}
          }, delay);
        })(delays[i]);
      }
    }
    function wasHandled(target) {
      if (handled) return handled.has(target);
      return handledFallback.indexOf(target) !== -1;
    }
    function markHandled(target) {
      if (handled) handled.add(target); else handledFallback.push(target);
    }
    function clickButton(el) {
      if (!el || el.disabled || (el.getAttribute && el.getAttribute('aria-disabled') === 'true')) return false;
      if (handledButtons && handledButtons.has(el)) return false;
      if (handledButtons) handledButtons.add(el);
      try { el.click(); } catch (e) {
        try {
          el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, view: window }));
        } catch (e2) { return false; }
      }
      var root = bannerRootFor(el);
      if (root) {
        if (!wasHandled(root)) {
          markHandled(root);
          reportCookieRejected();
        }
        hideLater(root);
      } else {
        reportCookieRejected();
      }
      return true;
    }
    function findInDocument(doc) {
      var roots = rootsFor(doc);
      var i, j, k, el, found;
      // 1) Botones concretos de los CMP más habituales.
      for (i = 0; i < DIRECT.length; i++) {
        for (j = 0; j < roots.length; j++) {
          found = safeQA(roots[j], DIRECT[i]);
          for (k = 0; k < found.length; k++) {
            el = found[k];
            if (isVisible(el) && clickButton(el)) return true;
          }
        }
      }
      // 2) Dentro de contenedores de cookies/diálogos de consentimiento.
      var containers = [];
      for (j = 0; j < roots.length; j++) {
        found = safeQA(roots[j], CONTAINERS);
        for (k = 0; k < found.length; k++) {
          if (containers.indexOf(found[k]) === -1) containers.push(found[k]);
        }
      }
      for (i = 0; i < containers.length; i++) {
        var c = containers[i];
        // <body class="has-cookie-banner"> no convierte la página entera en un aviso.
        if (isPageRoot(c) || !isVisible(c)) continue;
        var cText = norm(c.innerText || c.textContent || '');
        if (cText.length < 6) continue;
        var known = false;
        try { known = c.matches(KNOWN); } catch (e) {}
        if (!known && !looksLikeCookieText(c)) continue;
        var btns = safeQA(c, 'button, a, [role="button"], input[type="button"], input[type="submit"]');
        var weakPick = null;
        for (k = 0; k < btns.length; k++) {
          var b = btns[k];
          if (!isVisible(b)) continue;
          var lvl = matchText(btnText(b));
          if (lvl === 3) {
            if (clickButton(b)) return true;
          } else if (lvl === 1 && !weakPick) {
            weakPick = b;
          }
        }
        if (weakPick && clickButton(weakPick)) return true;
      }
      // 3) Frases inequívocas ("Rechazar todo", "Reject all"...) en avisos que no
      // encajan con los contenedores anteriores.
      var all = [];
      for (j = 0; j < roots.length; j++) {
        found = safeQA(roots[j], 'button, [role="button"], input[type="button"], input[type="submit"], a');
        for (k = 0; k < found.length; k++) all.push(found[k]);
      }
      for (i = 0; i < all.length; i++) {
        el = all[i];
        var t = btnText(el);
        if (!t || t.length > 64) continue;
        if (matchText(t) !== 3) continue;
        if (isVisible(el) && inCookieBanner(el) && clickButton(el)) return true;
      }
      return false;
    }
    function findInFrame(doc, depth) {
      if (findInDocument(doc)) return true;
      if (depth >= 2) return false;
      var frames;
      try { frames = doc.querySelectorAll('iframe'); } catch (e) { return false; }
      for (var i = 0; i < frames.length && i < 12; i++) {
        try {
          var fd = frames[i].contentDocument;
          if (fd && fd.documentElement && findInFrame(fd, depth + 1)) return true;
        } catch (e) {}
      }
      return false;
    }
    function burst() {
      setTimeout(run, 350);
      setTimeout(run, 950);
      setTimeout(run, 1900);
    }
    function run() {
      if (running) return;
      running = true;
      try {
        if (findInFrame(document, 0)) burst();
      } catch (e) {}
      running = false;
    }
    var started = Date.now();
    var lastMutationRun = 0;
    run();
    setInterval(function () {
      run();
    }, 1100);
    if (document.documentElement && typeof MutationObserver === 'function') {
      try {
        var obs = new MutationObserver(function () {
          var now = Date.now();
          var gap = (now - started > 30000) ? 1500 : 600;
          if (now - lastMutationRun < gap) return;
          lastMutationRun = now;
          setTimeout(run, 80);
        });
        obs.observe(document.documentElement, { childList: true, subtree: true });
      } catch (e) {}
    }
  }
"##;

/// La línea que pone en marcha el auto-rechazo de cookies.
const COOKIE_CALL: &str = "  try { chrustShieldCookies(); } catch (e) {}\n";

/// El script de inicialización, con o sin el auto-rechazo de cookies.
pub fn script_for(script: &str, reject_cookies: bool) -> String {
    if reject_cookies {
        script.to_string()
    } else {
        script.replace(COOKIE_CALL, "")
    }
}

fn build_init_script(
    generic_selectors: &[String],
    domain_selectors: &[(Vec<String>, Vec<String>)],
) -> String {
    let generic_css = css_for_selectors(generic_selectors);

    let mut rules = String::new();
    for (domains, selectors) in domain_selectors {
        let css = css_for_selectors(selectors);
        rules.push_str("    { \"domains\": [");
        for (i, domain) in domains.iter().enumerate() {
            if i > 0 {
                rules.push_str(", ");
            }
            rules.push_str(&js_string(domain));
        }
        rules.push_str("], \"css\": ");
        rules.push_str(&js_string(&css));
        rules.push_str(" },\n");
    }

    let mut yt_hosts = String::new();
    for (i, host) in YOUTUBE_HOSTS.iter().enumerate() {
        if i > 0 {
            yt_hosts.push_str(", ");
        }
        yt_hosts.push_str(&js_string(host));
    }

    let mut script = String::with_capacity(32 * 1024);
    script.push_str(
        "(function () {\n  'use strict';\n  if (window.__chrustShieldLoaded) return;\n  window.__chrustShieldLoaded = true;\n  var host = '';\n  try { host = (location.hostname || '').toLowerCase(); } catch (e) {}\n",
    );
    script.push_str(JS_HELPERS);
    script.push_str(&format!(
        "  inject({}, '__chrust_shield_generic');\n",
        js_string(&generic_css)
    ));
    script.push_str("  var RULES = [\n");
    script.push_str(&rules);
    script.push_str("  ];\n");
    script.push_str("  for (var r = 0; r < RULES.length; r++) {\n    if (matches(RULES[r].domains)) inject(RULES[r].css, '__chrust_shield_' + r);\n  }\n");
    script.push_str(YOUTUBE_SCRIPTLET_JS);
    script.push_str(&format!(
        "  if (matches([{}])) {{\n    try {{ chrustShieldYoutube(); }} catch (e) {{}}\n  }}\n",
        yt_hosts
    ));
    script.push_str(COOKIE_SCRIPT_JS);
    script.push_str(COOKIE_CALL);
    script.push_str("})();\n");
    script
}

/// Sitio al que pertenece una página web, sin `www.`.
pub fn site_of(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return None;
    }
    let host = host_of_url(&lower)?;
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
}

/// Una excepción vale para el sitio y sus subdominios.
pub fn is_excepted(url: &str, exceptions: &[String]) -> bool {
    site_of(url).is_some_and(|host| {
        exceptions.iter().any(|site| {
            host == *site
                || host
                    .strip_suffix(site.as_str())
                    .is_some_and(|rest| rest.ends_with('.'))
        })
    })
}

/// Envuelve el script para que no actúe en los sitios exceptuados. En los
/// marcos se mira la página de arriba, que es la que el usuario ha exceptuado.
pub fn script_with_exceptions(script: &str, exceptions: &[String]) -> String {
    if exceptions.is_empty() {
        return script.to_string();
    }
    let sites: Vec<String> = exceptions.iter().map(|site| js_string(site)).collect();
    format!(
        "(function () {{\n  var sites = [{}];\n  var top = location.hostname;\n  try {{\n    var o = location.ancestorOrigins;\n    if (o && o.length) top = new URL(o[o.length - 1]).hostname;\n  }} catch (e) {{}}\n  top = String(top).toLowerCase().replace(/^www\\./, '');\n  if (sites.some(function (s) {{ return top === s || top.endsWith('.' + s); }})) return;\n{}\n}})();\n",
        sites.join(", "),
        script
    )
}

// ---------------------------------------------------------------------------
// Pruebas
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn blocker() -> Blocker {
        Blocker::with_default_rules()
    }

    #[test]
    fn bloquea_redes_de_anuncios_conocidas() {
        let b = blocker();
        assert!(b.should_block(
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
            "https://elpais.com/",
            ResourceKind::Script
        ));
        assert!(b.should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/",
            ResourceKind::Script
        ));
        assert!(b.should_block(
            "https://www.google-analytics.com/g/collect?v=2&tid=G-XXXX",
            "https://example.com/",
            ResourceKind::Xhr
        ));
        assert!(b.should_block(
            "https://www.facebook.com/tr/?id=123&ev=PageView",
            "https://tienda.example/",
            ResourceKind::Image
        ));
        assert!(b.should_block(
            "https://static.criteo.net/js/ld/ld.js",
            "https://example.com/",
            ResourceKind::Script
        ));
    }

    #[test]
    fn no_bloquea_google_ni_youtube() {
        let b = blocker();
        for url in [
            "https://www.google.com/",
            "https://www.google.com/search?q=rust+lang",
            "https://www.google.es/search?q=noticias",
            "https://www.youtube.com/",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://rr3---sn-abc.googlevideo.com/videoplayback?expire=1",
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
            "https://github.com/rust-lang/rust",
            "https://es.wikipedia.org/wiki/Rust",
            "https://fonts.googleapis.com/css2?family=Inter",
            "https://cdn.jsdelivr.net/npm/three@0.160.0/build/three.min.js",
        ] {
            assert!(
                !b.should_block(url, "https://www.google.com/", ResourceKind::Document),
                "no debería bloquear {url}"
            );
            assert!(
                !b.should_block(url, "https://www.youtube.com/", ResourceKind::Script),
                "no debería bloquear {url}"
            );
        }
    }

    #[test]
    fn excepcion_de_youtube_permite_anuncios_y_el_scriptlet_los_salta() {
        let b = blocker();
        let page = "https://www.youtube.com/watch?v=abc";
        assert!(!b.should_block(
            "https://googleads.g.doubleclick.net/pagead/ads?client=ca-pub-1",
            page,
            ResourceKind::Xhr
        ));
        assert!(!b.should_block(
            "https://www.googlesyndication.com/pagead/js/adsbygoogle.js",
            page,
            ResourceKind::Script
        ));
        // En cualquier otro sitio sí se bloquean.
        assert!(b.should_block(
            "https://googleads.g.doubleclick.net/pagead/ads?client=ca-pub-1",
            "https://elpais.com/",
            ResourceKind::Xhr
        ));
        // El script incluye el saltador de anuncios de YouTube.
        assert!(b.init_script.contains("chrustShieldYoutube"));
        assert!(b.init_script.contains("ytp-ad-skip-button"));
    }

    #[test]
    fn third_party_y_domain() {
        let b = blocker();
        // Píxel de Facebook: bloqueado en webs de terceros, permitido en facebook.com.
        assert!(b.should_block(
            "https://www.facebook.com/tr/?id=123",
            "https://noticias.example/",
            ResourceKind::Image
        ));
        assert!(!b.should_block(
            "https://www.facebook.com/tr/?id=123",
            "https://www.facebook.com/",
            ResourceKind::Xhr
        ));
        // GA4: solo third-party.
        assert!(b.should_block(
            "https://analytics.google.com/g/collect?v=2",
            "https://example.org/",
            ResourceKind::Xhr
        ));
        assert!(!b.should_block(
            "https://analytics.google.com/g/collect?v=2",
            "https://analytics.google.com/analytics/web/",
            ResourceKind::Xhr
        ));
    }

    #[test]
    fn opciones_de_tipo_y_dominio() {
        let b = Blocker::from_rules(
            "||tracker.example^$script,third-party,domain=noticias.example|~sin-ads.noticias.example\n\
             ||solo-imagen.example^$image\n\
             @@||tracker.example^$domain=permitido.example\n",
        );
        // Script de terceros desde noticias.example: bloqueado.
        assert!(b.should_block(
            "https://cdn.tracker.example/t.js",
            "https://noticias.example/portada",
            ResourceKind::Script
        ));
        // Imagen: el tipo no coincide, no se bloquea.
        assert!(!b.should_block(
            "https://cdn.tracker.example/pixel.png",
            "https://noticias.example/portada",
            ResourceKind::Image
        ));
        // Same-site: no es third-party.
        assert!(!b.should_block(
            "https://cdn.tracker.example/t.js",
            "https://tracker.example/",
            ResourceKind::Script
        ));
        // Dominio excluido con ~.
        assert!(!b.should_block(
            "https://cdn.tracker.example/t.js",
            "https://sin-ads.noticias.example/",
            ResourceKind::Script
        ));
        // Excepción por dominio.
        assert!(!b.should_block(
            "https://cdn.tracker.example/t.js",
            "https://permitido.example/",
            ResourceKind::Script
        ));
        // Solo imagen.
        assert!(b.should_block(
            "https://solo-imagen.example/a.png",
            "https://otra.example/",
            ResourceKind::Image
        ));
        assert!(!b.should_block(
            "https://solo-imagen.example/a.js",
            "https://otra.example/",
            ResourceKind::Script
        ));
    }

    #[test]
    fn comodines_y_anclas() {
        let b = Blocker::from_rules(
            "/ads/banner*.gif\n\
             |https://malo.example/inicio\n\
             ||ruta.example/anuncio^|\n",
        );
        assert!(b.should_block(
            "https://cdn.example/img/ads/banner_300x250.gif",
            "https://web.example/",
            ResourceKind::Image
        ));
        assert!(!b.should_block(
            "https://cdn.example/img/ads/banner_300x250.png",
            "https://web.example/",
            ResourceKind::Image
        ));
        assert!(b.should_block(
            "https://malo.example/inicio",
            "https://web.example/",
            ResourceKind::Other
        ));
        assert!(!b.should_block(
            "https://otro.example/?u=https://malo.example/inicio",
            "https://web.example/",
            ResourceKind::Other
        ));
        assert!(b.should_block(
            "https://ruta.example/anuncio",
            "https://web.example/",
            ResourceKind::Script
        ));
        assert!(b.should_block(
            "https://sub.ruta.example/anuncio/",
            "https://web.example/",
            ResourceKind::Script
        ));
        assert!(!b.should_block(
            "https://ruta.example/anuncio/extra",
            "https://web.example/",
            ResourceKind::Script
        ));
    }

    #[test]
    fn cosmetico_y_lista_por_defecto() {
        let b = blocker();
        assert!(b.stats.network_rules > 100);
        assert!(b.stats.cosmetic_rules > 30);
        assert!(b.init_script.contains(".adsbygoogle { display: none !important; }"));
        assert!(b.init_script.contains("data-text-ad"));
        assert!(b.init_script.contains("ytd-ad-slot-renderer"));
        assert!(b.init_script.contains("\"youtube.com\""));
    }

    #[test]
    fn opciones_desconocidas_no_bloquean() {
        let b = Blocker::from_rules("||tracker.example^$redirect=noop.js\n||otro.example^$match-case\n");
        assert!(!b.should_block(
            "https://tracker.example/a.js",
            "https://web.example/",
            ResourceKind::Script
        ));
        assert!(!b.should_block(
            "https://otro.example/a.js",
            "https://web.example/",
            ResourceKind::Script
        ));
    }

    #[test]
    fn separador_y_subdominios() {
        assert!(is_separator(b'/'));
        assert!(is_separator(b'?'));
        assert!(!is_separator(b'.'));
        assert!(!is_separator(b'a'));
        assert!(!is_separator(b'-'));
        assert_eq!(site_key("a.b.example.co.uk"), "example.co.uk");
        assert_eq!(site_key("www.example.com"), "example.com");
        assert_eq!(site_key("localhost"), "localhost");
    }

    #[test]
    fn lista_ampliada_bloquea_mas_redes_y_rastreadores() {
        let b = blocker();
        assert!(b.stats.network_rules > 180, "reglas de red: {}", b.stats.network_rules);
        assert!(b.stats.cosmetic_rules > 60, "reglas cosméticas: {}", b.stats.cosmetic_rules);
        for url in [
            "https://cdn.taboola.com/libtrc/loader.js",
            "https://sb.scorecardresearch.com/beacon.js",
            "https://static.hotjar.com/c/hotjar-1.js",
            "https://contextual.media.net/dmedianet.js",
            "https://c.amazon-adsystem.com/aax2/apstag.js",
            "https://www.clarity.ms/tag/abc123",
            "https://static.cloudflareinsights.com/beacon.min.js",
            "https://t.co/i/adsct?txn_id=1",
            "https://px.ads.linkedin.com/collect/?pid=1",
            "https://ct.pinterest.com/v3/?event=init",
            "https://analytics.tiktok.com/i18n/pixel/events.js",
            "https://www.googleadservices.com/pagead/conversion/123/",
            "https://www.googletagservices.com/tag/js/gpt.js",
            "https://cdn.connatix.com/min/connatix.player.js",
            "https://cdn.segment.com/analytics.js/v1/abc/analytics.min.js",
            "https://connect.securepubads.g.doubleclick.net/tag/js/gpt.js",
        ] {
            assert!(
                b.should_block(url, "https://noticias.example/", ResourceKind::Script),
                "debería bloquear {url}"
            );
        }
        // Sitios legítimos que no deben bloquearse.
        for url in [
            "https://www.linkedin.com/feed/",
            "https://www.tiktok.com/",
            "https://x.com/",
            "https://twitter.com/",
            "https://www.reddit.com/",
            "https://www.pinterest.com/",
            "https://www.amazon.com/",
            "https://accounts.google.com/",
            "https://consent.youtube.com/",
            "https://www.youtube.com/iframe_api",
            "https://i.ytimg.com/vi/abc/hqdefault.jpg",
            "https://cdn.syndication.twimg.com/",
        ] {
            assert!(
                !b.should_block(url, "https://www.google.com/", ResourceKind::Document),
                "no debería bloquear {url}"
            );
        }
    }

    #[test]
    fn bloquea_anuncios_detectados_en_pivigames() {
        let b = blocker();
        assert!(b.should_block(
            "https://server.cpmstar.com/view.aspx?poolid=12345",
            "https://pivigames.blog/",
            ResourceKind::Other
        ));
        assert!(b.should_block(
            "https://www.instant-gaming.com/api/banner/partner/loader.js",
            "https://pivigames.blog/",
            ResourceKind::Script
        ));
        assert!(b.should_block(
            "https://www.instant-gaming.com/api/banner/partner/style.css",
            "https://pivigames.blog/",
            ResourceKind::Stylesheet
        ));
        assert!(b.should_block(
            "https://stats.wp.com/e-202653.js",
            "https://pivigames.blog/",
            ResourceKind::Script
        ));
        assert!(
            !b.should_block(
                "https://www.instant-gaming.com/en/promo/christmas/",
                "https://pivigames.blog/",
                ResourceKind::Document
            ),
            "la regla no debe bloquear el sitio de Instant Gaming"
        );
        assert!(b.init_script.contains("pivigames.blog"));
        assert!(b.init_script.contains("#custom-promo-popup"));
    }

    #[test]
    fn script_incluye_auto_rechazo_de_cookies() {
        let b = blocker();
        for needle in [
            "chrustShieldCookies",
            "onetrust-reject-all-handler",
            "CybotCookiebotDialogBodyButtonDecline",
            "didomi-notice-disagree-button",
            "uc-deny-all-button",
            "rechazar todo",
            "reject all",
            "solo necesarias",
            "only necessary",
            "cmplz-deny",
            "chrust-shield:cookie",
            "chrustShieldYoutube",
            "mutedVideos",
        ] {
            assert!(b.init_script.contains(needle), "falta en el script: {needle}");
        }
    }

    #[test]
    fn excepciones_por_sitio() {
        let sites = vec!["example.com".to_string()];
        assert!(is_excepted("https://www.example.com/a", &sites));
        assert!(is_excepted("https://sub.example.com", &sites));
        assert!(!is_excepted("https://otroexample.com", &sites));
        assert!(!is_excepted("chrust://inicio", &sites));
        assert_eq!(script_with_exceptions("x();", &[]), "x();");
        assert!(script_with_exceptions("x();", &sites).contains("\"example.com\""));
    }

    #[test]
    fn el_rechazo_de_cookies_se_puede_apagar() {
        let script = &Blocker::with_default_rules().init_script;
        assert!(script_for(script, true).contains(COOKIE_CALL));
        let without = script_for(script, false);
        assert!(!without.contains(COOKIE_CALL));
        assert_eq!(without.len() + COOKIE_CALL.len(), script.len());
    }
}

//! O `index.html` autocontido: o tema do app com as fontes em `data:`, uma
//! `<section id="<nome>">` por tela, a navegação e o script que troca a rota.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::scaffold::RenderedScreen;

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Lê o tema do app, monta o `index.html` em `output_dir` e devolve o caminho.
pub(crate) fn write_index(
    workspace: &Path,
    screens: &[RenderedScreen],
    output_dir: &Path,
) -> Result<PathBuf> {
    let assets_dir = workspace.join("app/assets");
    let theme_path = assets_dir.join("theme.css");
    let theme = fs::read_to_string(&theme_path)
        .with_context(|| format!("não li o tema {}", theme_path.display()))?;
    let theme = inline_css_urls(&theme, &assets_dir)?;
    let screens = screens
        .iter()
        .map(|screen| inline_asset_sources(screen, &assets_dir))
        .collect::<Result<Vec<_>>>()?;
    fs::create_dir_all(output_dir)
        .with_context(|| format!("não criei a pasta de saída {}", output_dir.display()))?;
    let index = output_dir.join("index.html");
    fs::write(&index, index_html(&theme, &screens))
        .with_context(|| format!("não gravei {}", index.display()))?;
    Ok(index)
}

/// Troca cada `url(…)` relativo do CSS pelo arquivo em `data:` base64.
pub(crate) fn inline_css_urls(css: &str, assets_dir: &Path) -> Result<String> {
    rewrite_delimited(css, "url(", ')', |raw| {
        css_url_value(raw.trim().trim_matches(['\'', '"']), assets_dir)
    })
}

/// Reescreve cada trecho entre `open` e `close` com `rewrite`; o resto fica igual.
fn rewrite_delimited(
    text: &str,
    open: &str,
    close: char,
    mut rewrite: impl FnMut(&str) -> Result<String>,
) -> Result<String> {
    let mut rewritten = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(open) {
        let (before, after) = rest.split_at(start + open.len());
        rewritten.push_str(before);
        let end = after.find(close).with_context(|| {
            let excerpt: String = after.chars().take(40).collect();
            format!("`{open}` sem `{close}`: veio {excerpt:?}")
        })?;
        rewritten.push_str(&rewrite(&after[..end])?);
        rest = &after[end..];
    }
    rewritten.push_str(rest);
    Ok(rewritten)
}

fn css_url_value(target: &str, assets_dir: &Path) -> Result<String> {
    if target.starts_with("data:") || target.starts_with('#') {
        return Ok(format!("'{target}'"));
    }
    Ok(format!("'{}'", data_uri(&assets_dir.join(target))?))
}

/// O arquivo em `data:<tipo>;base64,…`, com o tipo pela extensão.
pub(crate) fn data_uri(path: &Path) -> Result<String> {
    let bytes = fs::read(path).with_context(|| format!("não li o asset {}", path.display()))?;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    let media_type = match extension {
        "woff2" => "font/woff2",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "application/octet-stream",
    };
    Ok(format!("data:{media_type};base64,{}", base64(&bytes)))
}

fn base64(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let padded = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let group = u32::from_be_bytes([0, padded[0], padded[1], padded[2]]);
        for index in 0..4 {
            let shift = 18 - 6 * index;
            let sextet = usize::try_from((group >> shift) & 0x3f).unwrap_or_default();
            let used = index <= chunk.len();
            encoded.push(if used {
                char::from(BASE64_ALPHABET[sextet])
            } else {
                '='
            });
        }
    }
    encoded
}

/// Fora do `dx`, um `asset!` (a marca do `TitleBar`) sai como o caminho
/// absoluto do arquivo: no HTML publicado ele não existe, então vira `data:`.
fn inline_asset_sources(screen: &RenderedScreen, assets_dir: &Path) -> Result<RenderedScreen> {
    let html = rewrite_delimited(&screen.html, "src=\"", '"', |source| {
        let asset = Path::new(source);
        if asset.starts_with(assets_dir) {
            return data_uri(asset);
        }
        Ok(source.to_owned())
    })?;
    Ok(RenderedScreen {
        name: screen.name.clone(),
        html,
    })
}

/// O documento inteiro: tema, navegação, uma seção por tela e o script da rota.
pub(crate) fn index_html(theme_css: &str, screens: &[RenderedScreen]) -> String {
    let mut page =
        format!("{PAGE_START}{theme_css}\n</style>\n<style>\n{MOCKUP_CSS}{PAGE_HEAD_END}");
    page.push_str(&navigation(screens));
    for screen in screens {
        let name = screen.name.as_str();
        let _ = writeln!(
            page,
            "<section id=\"{name}\" class=\"mockup-screen\">{}</section>",
            neutralize_scripts(&screen.html)
        );
    }
    let _ = write!(
        page,
        "<script>\n{ROUTE_SCRIPT}</script>\n</body>\n</html>\n"
    );
    page
}

const PAGE_START: &str = "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\">\n\
    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
    <title>Telas — Daidalos</title>\n<style>\n";

const PAGE_HEAD_END: &str = "</style>\n</head>\n<body>\n";

fn navigation(screens: &[RenderedScreen]) -> String {
    let mut nav = String::from("<nav class=\"mockup-nav\" aria-label=\"Telas\">\n");
    for screen in screens {
        let name = screen.name.as_str();
        let _ = writeln!(nav, "<a href=\"#{name}\">{name}</a>");
    }
    nav.push_str("</nav>\n");
    nav
}

/// O mockup é estático: um `<script>` vindo de tela fecharia o da rota antes
/// da hora, então sai como texto.
fn neutralize_scripts(html: &str) -> String {
    html.replace("</script", "&lt;/script")
        .replace("<script", "&lt;script")
}

const MOCKUP_CSS: &str = "\
.mockup-screen { height: 100vh; }
.mockup-screen[hidden] { display: none !important; }
.mockup-nav {
  position: fixed; left: 50%; bottom: 40px; transform: translateX(-50%); z-index: 1000;
  display: flex; gap: 4px; padding: 4px; border: 1px solid var(--color-border);
  border-radius: var(--radius-md, 6px); background: var(--color-card); opacity: 0.92;
  font: 500 12px/1 var(--font-mono);
}
.mockup-nav a { color: var(--color-muted-foreground); text-decoration: none; padding: 6px 8px; border-radius: 4px; }
.mockup-nav a[aria-current=\"page\"] { color: var(--color-foreground); background: var(--color-panel); }
";

const ROUTE_SCRIPT: &str = "\
const screens = Array.from(document.querySelectorAll('.mockup-screen'));
const links = Array.from(document.querySelectorAll('.mockup-nav a'));
function showRoute() {
  const wanted = decodeURIComponent(location.hash.slice(1));
  const current = screens.some((s) => s.id === wanted) ? wanted : screens[0].id;
  for (const screen of screens) screen.hidden = screen.id !== current;
  for (const link of links) {
    if (link.hash === '#' + current) link.setAttribute('aria-current', 'page');
    else link.removeAttribute('aria-current');
  }
}
window.addEventListener('hashchange', showRoute);
showRoute();
";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mockup::ScreenName;

    fn screen(name: &str, html: &str) -> RenderedScreen {
        RenderedScreen {
            name: ScreenName::parse(name).unwrap(),
            html: html.to_owned(),
        }
    }

    fn app_assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/assets")
    }

    #[test]
    fn base64_matches_the_rfc_vectors() {
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn theme_fonts_become_data_uris_without_relative_urls() {
        let theme = fs::read_to_string(app_assets().join("theme.css")).unwrap();
        let inlined = inline_css_urls(&theme, &app_assets()).unwrap();
        assert!(inlined.contains("url('data:font/woff2;base64,"));
        let relative = inlined.matches("url(").count() - inlined.matches("url('data:").count();
        assert_eq!(relative, 0, "sobrou url( relativo no tema");
    }

    #[test]
    fn missing_font_cites_the_path() {
        let message = format!(
            "{:#}",
            inline_css_urls("src: url('fonts/nao-existe.woff2');", &app_assets()).unwrap_err()
        );
        assert!(message.contains("nao-existe.woff2"), "{message}");
    }

    #[test]
    fn asset_source_inside_app_assets_becomes_data_uri() {
        let brand = app_assets().join("brand/daidalos-icon.svg");
        let html = format!(
            "<img src=\"{}\"><img src=\"https://x/y.png\">",
            brand.display()
        );
        let inlined = inline_asset_sources(&screen("moldura", &html), &app_assets()).unwrap();
        let expected_start = "<img src=\"data:image/svg+xml;base64,";
        assert!(inlined.html.starts_with(expected_start), "{}", inlined.html);
        assert!(
            inlined.html.ends_with("<img src=\"https://x/y.png\">"),
            "{}",
            inlined.html
        );
    }

    #[test]
    fn index_has_theme_sections_navigation_and_route_script() {
        let screens = [
            screen("moldura", "<p>A</p>"),
            screen("moldura-vazio", "<p>B</p>"),
        ];
        let page = index_html(".editor-frame { height: 100%; }", &screens);
        assert!(page.contains("<style>\n.editor-frame { height: 100%; }"));
        assert!(
            page.contains("<section id=\"moldura\" class=\"mockup-screen\"><p>A</p></section>")
        );
        assert!(page.contains("<section id=\"moldura-vazio\" class=\"mockup-screen\">"));
        assert!(page.contains("<a href=\"#moldura\">moldura</a>"));
        assert!(page.contains("<a href=\"#moldura-vazio\">moldura-vazio</a>"));
        assert!(page.contains("addEventListener('hashchange', showRoute)"));
    }

    #[test]
    fn screen_script_tags_are_escaped() {
        let page = index_html("", &[screen("moldura", "<script>alert(1)</script>")]);
        assert!(page.contains("&lt;script>alert(1)&lt;/script>"));
        assert_eq!(
            page.matches("</script>").count(),
            1,
            "só o script da rota fecha"
        );
    }
}

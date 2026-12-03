use anyhow::{bail, Context, Result};
use base64::Engine;
use futures_util::StreamExt;
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};
use url::Url;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRequest {
    pub mode: String,
    pub category: Option<u16>,
    pub query: String,
    pub page: u16,
    pub sort: String,
}
#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFont {
    pub id: String,
    pub name: String,
    pub author: String,
    pub license: String,
    pub category: String,
    pub page_url: String,
    pub preview_url: Option<String>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPage {
    pub fonts: Vec<CatalogFont>,
    pub page: u16,
    pub has_next: bool,
    pub source_url: String,
    pub cached: bool,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Category {
    pub id: u16,
    pub name: String,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct CategoryGroup {
    pub name: String,
    pub categories: Vec<Category>,
}

type HtmlCache = VecDeque<(String, Instant, String)>;
pub struct Catalog {
    client: reqwest::Client,
    html: Mutex<HtmlCache>,
    images: Mutex<VecDeque<(String, String)>>,
    image_permits: tokio::sync::Semaphore,
    page_permits: tokio::sync::Semaphore,
}
impl Catalog {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DafontBrowser/0.2")
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 4 || !allowed(attempt.url()) {
                    attempt.error("DaFont redirected to an unsupported address")
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Self {
            client,
            html: Mutex::new(VecDeque::new()),
            images: Mutex::new(VecDeque::new()),
            image_permits: tokio::sync::Semaphore::new(4),
            page_permits: tokio::sync::Semaphore::new(2),
        })
    }
    async fn bytes(&self, url: &Url, limit: usize) -> Result<Vec<u8>> {
        if !allowed(url) {
            bail!("Unsupported DaFont address.");
        }
        let response = self
            .client
            .get(url.clone())
            .header("Referer", "https://www.dafont.com/")
            .send()
            .await?
            .error_for_status()?;
        if response.content_length().is_some_and(|n| n > limit as u64) {
            bail!("DaFont returned an oversized response.");
        }
        let mut output = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if output.len() + chunk.len() > limit {
                bail!("DaFont returned an oversized response.");
            }
            output.extend_from_slice(&chunk);
        }
        Ok(output)
    }
    async fn html(&self, url: &Url, refresh: bool) -> Result<(String, bool)> {
        let key = url.to_string();
        let cached = self
            .html
            .lock()
            .unwrap()
            .iter()
            .find(|(k, _, _)| k == &key)
            .cloned();
        if !refresh {
            if let Some((_, time, content)) = &cached {
                if time.elapsed() < Duration::from_secs(300) {
                    return Ok((content.clone(), false));
                }
            }
        }
        let _permit = self.page_permits.acquire().await?;
        match self.bytes(url, 2 * 1024 * 1024).await {
            Ok(bytes) => {
                let html = encoding_rs::WINDOWS_1252.decode(&bytes).0.into_owned();
                if html.contains("cf-chl-") || html.contains("Just a moment...") {
                    bail!("DaFont needs a browser check. Open DaFont and try again afterward.");
                }
                let mut cache = self.html.lock().unwrap();
                cache.retain(|(k, _, _)| k != &key);
                cache.push_back((key, Instant::now(), html.clone()));
                while cache.len() > 16 {
                    cache.pop_front();
                }
                Ok((html, false))
            }
            Err(e) => {
                if let Some((_, _, content)) = cached {
                    Ok((content, true))
                } else {
                    Err(e).context("Could not reach DaFont. Check your connection and try again.")
                }
            }
        }
    }
    pub async fn page(&self, request: CatalogRequest, refresh: bool) -> Result<CatalogPage> {
        let url = listing_url(&request)?;
        let (html, cached) = self.html(&url, refresh).await?;
        let mut page = parse_page(&html, &url, request.page)?;
        page.cached = cached;
        Ok(page)
    }
    pub async fn categories(&self) -> Result<Vec<CategoryGroup>> {
        let (html, _) = self
            .html(&Url::parse("https://www.dafont.com/themes.php")?, false)
            .await?;
        parse_categories(&html)
    }
    pub async fn fallback_previews(&self, page_url: String) -> Result<Vec<String>> {
        let mut url = Url::parse(&page_url)?;
        if !crate::website(&url) || !allowed(&url) || !url.path().ends_with(".font") {
            bail!("Unsupported font page.");
        }
        url.set_query(None);
        url.set_fragment(None);
        let (html, _) = self.html(&url, false).await?;
        Ok(detail_previews(&html, &url))
    }
    pub async fn preview(&self, source: String) -> Result<String> {
        let url = Url::parse(&source)?;
        validate_preview(&url)?;
        {
            let mut cache = self.images.lock().unwrap();
            if let Some(index) = cache.iter().position(|(key, _)| key == &source) {
                let entry = cache.remove(index).unwrap();
                let result = entry.1.clone();
                cache.push_back(entry);
                return Ok(result);
            }
        }
        let _permit = self.image_permits.acquire().await?;
        // Recheck after waiting so identical preview requests share cached bytes.
        if let Some((_, image)) = self
            .images
            .lock()
            .unwrap()
            .iter()
            .find(|(k, _)| k == &source)
        {
            return Ok(image.clone());
        }
        let bytes = self.bytes(&url, 512 * 1024).await?;
        let mime =
            image_mime(&bytes).context("DaFont did not return a supported preview image.")?;
        let image = format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        );
        let mut cache = self.images.lock().unwrap();
        cache.push_back((source, image.clone()));
        while cache.len() > 48
            || cache.iter().map(|(_, v)| v.len()).sum::<usize>() > 6 * 1024 * 1024
        {
            cache.pop_front();
        }
        Ok(image)
    }
}

fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}
fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(
            url.host_str(),
            Some("www.dafont.com" | "dafont.com" | "img.dafont.com")
        )
}
fn validate_preview(url: &Url) -> Result<()> {
    if !allowed(url)
        || !((url.host_str() == Some("img.dafont.com") && url.path() == "/preview.php")
            || (url.host_str() == Some("www.dafont.com")
                && url.path().starts_with("/img/preview/")))
    {
        bail!("Unsupported preview address.");
    }
    if url.as_str().len() > 2048 {
        bail!("Preview address is too long.");
    }
    Ok(())
}
pub fn listing_url(request: &CatalogRequest) -> Result<Url> {
    if request.page == 0
        || request.page > 1000
        || request.query.chars().count() > 120
        || !["date", "pop"].contains(&request.sort.as_str())
    {
        bail!("Invalid catalogue filters.");
    }
    let path = match request.mode.as_str() {
        "new" => "new.php",
        "top" => "top.php",
        "search" => "search.php",
        "category" if request.category == Some(0) => "bitmap.php",
        "category" => "theme.php",
        _ => bail!("Unknown catalogue view."),
    };
    let mut url = Url::parse(&format!("https://www.dafont.com/{path}"))?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("page", &request.page.to_string())
            .append_pair("fpp", "25")
            .append_pair("text", "The quick brown fox")
            .append_pair("psize", "l")
            .append_pair("sort", &request.sort);
        if request.mode == "search" {
            pairs.append_pair("q", request.query.trim());
        }
        if request.mode == "category" && request.category != Some(0) {
            let cat = request
                .category
                .filter(|n| *n > 0 && *n < 1000)
                .context("Choose a category.")?;
            pairs.append_pair("cat", &cat.to_string());
        }
    }
    Ok(url)
}
fn selector(s: &str) -> Selector {
    Selector::parse(s).expect("Static catalogue selector")
}
fn text(element: ElementRef<'_>) -> String {
    element
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn image_style(style: &str, base: &Url) -> Option<String> {
    let raw = style
        .split("url(")
        .nth(1)?
        .split(')')
        .next()?
        .trim()
        .trim_matches(['\'', '"']);
    let url = base.join(raw).ok()?;
    validate_preview(&url).ok()?;
    Some(url.to_string())
}
fn element_preview(element: ElementRef<'_>, base: &Url) -> Option<String> {
    if let Some(image) = element
        .value()
        .attr("style")
        .and_then(|s| image_style(s, base))
    {
        return Some(image);
    }
    element
        .select(&selector("img[src], img[data-src], [style]"))
        .find_map(|el| {
            if let Some(image) = el.value().attr("style").and_then(|s| image_style(s, base)) {
                return Some(image);
            }
            let image = base
                .join(
                    el.value()
                        .attr("src")
                        .or_else(|| el.value().attr("data-src"))?,
                )
                .ok()?;
            validate_preview(&image).ok()?;
            Some(image.to_string())
        })
}
fn detail_previews(html: &str, base: &Url) -> Vec<String> {
    let document = Html::parse_document(html);
    let mut images = Vec::new();
    for element in document.select(&selector(".preview, .preview_l, .preview_s, .preview_xs")) {
        if let Some(image) = element_preview(element, base) {
            if !images.contains(&image) {
                images.push(image);
            }
        }
        if images.len() >= 4 {
            break;
        }
    }
    images
}
pub fn parse_page(html: &str, url: &Url, page: u16) -> Result<CatalogPage> {
    let document = Html::parse_document(html);
    let mut fonts = Vec::new();
    for header in document.select(&selector(".lv1left")) {
        let link = header
            .select(&selector("a[href]"))
            .find(|a| a.value().attr("href").is_some_and(|h| h.contains(".font")));
        let name = if let Some(link) = link {
            text(link)
        } else {
            let mut name = String::new();
            for child in header.children() {
                if let Some(el) = ElementRef::wrap(child) {
                    if el.value().classes().any(|c| c == "contain")
                        || el.value().attr("href").is_some_and(|h| h.contains(".d"))
                    {
                        break;
                    }
                    name.push_str(&el.text().collect::<String>());
                } else if let Some(node) = child.value().as_text() {
                    name.push_str(&node.text);
                }
            }
            let name = name.trim();
            name.strip_suffix(" by").unwrap_or(name).trim().to_string()
        };
        let mut page_url = link
            .and_then(|a| a.value().attr("href"))
            .and_then(|h| url.join(h).ok());
        let author = header
            .select(&selector("a[href]"))
            .find(|a| {
                a.value()
                    .attr("href")
                    .is_some_and(|h| h.contains(".d") && !h.contains(".font"))
            })
            .map(text)
            .unwrap_or_default();
        let mut id = None;
        let mut license = String::new();
        let mut category = String::new();
        let mut preview_url = None;
        for node in header.next_siblings() {
            let Some(el) = ElementRef::wrap(node) else {
                continue;
            };
            if el.value().classes().any(|c| c == "lv1left") {
                break;
            }
            if el.value().classes().any(|c| c == "lv1right") {
                category = text(el);
            }
            if el.value().classes().any(|c| c == "lv2right") {
                license = el
                    .select(&selector("a[href*='copyright']"))
                    .next()
                    .map(text)
                    .unwrap_or_default();
            }
            if let Some(a) = el.select(&selector("a.dl[href]")).next() {
                if let Ok(download) = url.join(a.value().attr("href").unwrap_or("")) {
                    if crate::download_host(&download) {
                        id = download
                            .query_pairs()
                            .find(|(k, _)| k == "f")
                            .map(|(_, v)| v.into_owned());
                    }
                }
            }
            if el
                .value()
                .classes()
                .any(|c| matches!(c, "preview" | "preview_l" | "preview_s" | "preview_xs"))
            {
                preview_url = element_preview(el, url);
                if page_url.is_none() {
                    page_url = el
                        .select(&selector("a[href*='.font']"))
                        .next()
                        .and_then(|a| a.value().attr("href"))
                        .and_then(|h| url.join(h).ok());
                }
            }
        }
        let Some(id) = id.filter(|id| crate::model::validate_id(id).is_ok()) else {
            continue;
        };
        let Some(mut page_url) = page_url else {
            continue;
        };
        page_url.set_query(None);
        if !crate::website(&page_url) || name.is_empty() {
            continue;
        }
        if !fonts.iter().any(|font: &CatalogFont| font.id == id) {
            fonts.push(CatalogFont {
                id,
                name,
                author,
                license,
                category: category.trim_start_matches("in ").into(),
                page_url: page_url.into(),
                preview_url,
            });
        }
        if fonts.len() >= 50 {
            break;
        }
    }
    let has_next = document.select(&selector("a[href]")).any(|a| {
        url.join(a.value().attr("href").unwrap_or(""))
            .ok()
            .is_some_and(|u| {
                u.path() == url.path()
                    && u.query_pairs()
                        .any(|(k, v)| k == "page" && v.parse::<u16>().is_ok_and(|n| n > page))
            })
    });
    if fonts.is_empty()
        && !html.contains("No fonts")
        && !html.contains("No results")
        && !html.contains("no results")
        && !html.contains("No font found")
        && !html.contains("0 font on DaFont")
    {
        bail!("DaFont returned an unrecognized catalogue page. Try again or open DaFont.");
    }
    Ok(CatalogPage {
        fonts,
        page,
        has_next,
        source_url: url.to_string(),
        cached: false,
    })
}
pub fn parse_categories(html: &str) -> Result<Vec<CategoryGroup>> {
    let doc = Html::parse_document(html);
    let base = Url::parse("https://www.dafont.com/")?;
    let mut groups = Vec::new();
    for heading in doc.select(&selector(".metacat")) {
        let name = text(heading);
        let mut categories = Vec::new();
        for sibling in heading.next_siblings().filter_map(ElementRef::wrap) {
            if sibling.value().classes().any(|c| c == "metacat") {
                break;
            }
            if !sibling.value().classes().any(|c| c == "catpp") {
                continue;
            }
            for a in sibling.select(&selector("a[href]")) {
                if let Ok(url) = base.join(a.value().attr("href").unwrap_or("")) {
                    if url.path() == "/bitmap.php" {
                        categories.push(Category {
                            id: 0,
                            name: text(a),
                        });
                    } else if let Some(id) = url
                        .query_pairs()
                        .find(|(k, _)| k == "cat")
                        .and_then(|(_, v)| v.parse::<u16>().ok())
                    {
                        categories.push(Category { id, name: text(a) });
                    }
                }
            }
            break;
        }
        if !categories.is_empty() {
            groups.push(CategoryGroup { name, categories });
        }
    }
    if groups.is_empty() {
        bail!("DaFont categories could not be read. Try again.");
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_images_accept_supported_formats_and_reject_html() {
        assert_eq!(image_mime(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(image_mime(b"GIF89arest"), Some("image/gif"));
        assert_eq!(image_mime(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
        assert_eq!(image_mime(b"RIFF0000WEBPrest"), Some("image/webp"));
        assert_eq!(image_mime(b"<html>Unavailable</html>"), None);
        assert_eq!(image_mime(b"<svg></svg>"), None);
    }
    #[test]
    fn detail_fallbacks_read_nested_images_and_reject_untrusted_sources() {
        let html = r#"<div class="preview_l"><img src="/img/preview/t/e/test0.png"></div><div class="preview" style="background-image:url(//img.dafont.com/preview.php?ttf=test1)"></div><div class="preview"><img src="https://evil.test/tracker.png"></div><div class="preview"><img src="/img/preview/t/e/test0.png"></div>"#;
        let result = detail_previews(
            html,
            &Url::parse("https://www.dafont.com/test.font").unwrap(),
        );
        assert_eq!(result.len(), 2);
        assert_eq!(
            result[0],
            "https://www.dafont.com/img/preview/t/e/test0.png"
        );
        assert_eq!(result[1], "https://img.dafont.com/preview.php?ttf=test1");
    }
    #[test]
    fn highlighted_search_results_and_empty_search_are_parsed() {
        let html = r#"<div class="lv1left"><span class="highlight">Bebas</span> Neue<span class="contain">à</span> by <a href="author.d123">Author</a></div><div class="lv1right">in Basic &gt; Sans serif</div><div class="lv2right"><a href="faq.php#copyright">100% Free</a></div><div class="dlbox"><a class="dl" href="//dl.dafont.com/dl/?f=bebas_neue">Download</a></div><div class="preview_l" style="background-image:url(//img.dafont.com/preview.php?ttf=bebas_neue0&amp;text=Test)"><a href="bebas-neue.font?text=Test"></a></div>"#;
        let url = Url::parse("https://www.dafont.com/search.php?q=Bebas").unwrap();
        let result = parse_page(html, &url, 1).unwrap();
        assert_eq!(result.fonts[0].name, "Bebas Neue");
        assert_eq!(result.fonts[0].id, "bebas_neue");
        assert_eq!(
            result.fonts[0].page_url,
            "https://www.dafont.com/bebas-neue.font"
        );
        assert!(parse_page("<div>0 font on DaFont for xyz</div>", &url, 1)
            .unwrap()
            .fonts
            .is_empty());
    }
    #[test]
    fn query_is_encoded_and_hosts_are_restricted() {
        let q = CatalogRequest {
            mode: "search".into(),
            category: None,
            query: "a & b".into(),
            page: 1,
            sort: "date".into(),
        };
        assert!(listing_url(&q)
            .unwrap()
            .query_pairs()
            .any(|(k, v)| k == "q" && v == "a & b"));
        for s in [
            "https://evil.test/preview.php",
            "https://img.dafont.com.evil.test/preview.php",
            "http://img.dafont.com/preview.php",
            "https://www.dafont.com/dl/?f=x",
        ] {
            assert!(validate_preview(&Url::parse(s).unwrap()).is_err());
        }
    }
    #[test]
    #[ignore = "requires local unbundled live-site fixtures"]
    fn real_pages_parse() {
        let html = std::fs::read("../artifacts/dafont-catalog.html").unwrap();
        let html = encoding_rs::WINDOWS_1252.decode(&html).0.into_owned();
        let page = parse_page(
            &html,
            &Url::parse("https://www.dafont.com/new.php").unwrap(),
            1,
        )
        .unwrap();
        assert!(page.fonts.len() >= 20);
        assert!(page
            .fonts
            .iter()
            .all(|f| f.preview_url.is_some() && !f.name.is_empty()));
        let html = std::fs::read("../artifacts/dafont-themes.html").unwrap();
        let html = encoding_rs::WINDOWS_1252.decode(&html).0.into_owned();
        let groups = parse_categories(&html).unwrap();
        assert!(groups.len() >= 8);
        assert!(groups
            .iter()
            .flat_map(|g| &g.categories)
            .any(|c| c.id == 501 && c.name == "Sans serif"));
    }
}

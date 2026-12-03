#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod adblock;
mod catalog;
mod fonts;
mod manager;
mod model;

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use model::{Pack, Settings, Snapshot, Store};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, Webview, WebviewUrl};
use url::Url;

#[derive(Clone)]
struct Shared {
    store: Arc<Mutex<Store>>,
    operation: Arc<tokio::sync::Mutex<()>>,
    blocked: Arc<std::sync::atomic::AtomicUsize>,
}
fn local(caller: &Webview) -> Result<(), String> {
    if caller.label() != "main" {
        return Err("Only the local application can perform this action.".into());
    }
    let url = caller.url().map_err(|e| e.to_string())?;
    if !(url.scheme() == "tauri"
        || url.host_str() == Some("tauri.localhost")
        || (cfg!(debug_assertions)
            && url.host_str() == Some("127.0.0.1")
            && url.port() == Some(1420)))
    {
        return Err("Untrusted application origin.".into());
    }
    Ok(())
}
fn notify(app: &tauri::AppHandle) {
    let shared = app.state::<Shared>();
    if let Ok(store) = shared.store.lock() {
        let _ = app.emit_to("main", "state-changed", &store.data);
    };
}
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
fn snapshot(caller: Webview, state: tauri::State<Shared>) -> Result<Snapshot, String> {
    local(&caller)?;
    Ok(state.store.lock().map_err(error)?.data.clone())
}

#[tauri::command]
async fn catalog_page(
    caller: Webview,
    state: tauri::State<'_, catalog::Catalog>,
    request: catalog::CatalogRequest,
    refresh: bool,
) -> Result<catalog::CatalogPage, String> {
    local(&caller)?;
    state
        .page(request, refresh)
        .await
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn catalog_categories(
    caller: Webview,
    state: tauri::State<'_, catalog::Catalog>,
) -> Result<Vec<catalog::CategoryGroup>, String> {
    local(&caller)?;
    state.categories().await.map_err(error)
}
#[tauri::command]
async fn catalog_preview(
    caller: Webview,
    state: tauri::State<'_, catalog::Catalog>,
    url: String,
) -> Result<String, String> {
    local(&caller)?;
    state.preview(url).await.map_err(error)
}
#[tauri::command]
async fn catalog_preview_fallbacks(
    caller: Webview,
    state: tauri::State<'_, catalog::Catalog>,
    page_url: String,
) -> Result<Vec<String>, String> {
    local(&caller)?;
    state.fallback_previews(page_url).await.map_err(error)
}
#[tauri::command]
fn collect_font(
    caller: Webview,
    app: tauri::AppHandle,
    state: tauri::State<Shared>,
    font: catalog::CatalogFont,
) -> Result<Snapshot, String> {
    local(&caller)?;
    let page_url = Url::parse(&font.page_url).map_err(error)?;
    if !website(&page_url) || !page_url.path().ends_with(".font") {
        return Err("Unsupported font page.".into());
    }
    let mut store = state.store.lock().map_err(error)?;
    store
        .add(&font.id, &font.name, &font.license)
        .map_err(error)?;
    if let Some(p) = store.data.packs.iter_mut().find(|p| p.id == font.id) {
        p.page_url = font.page_url;
        p.category = font.category;
        p.author = font.author;
    }
    store.save().map_err(error)?;
    let result = store.data.clone();
    drop(store);
    notify(&app);
    sync_site(&app);
    Ok(result)
}

#[tauri::command]
async fn scan_fonts(caller: Webview, app: tauri::AppHandle) -> Result<manager::Scan, String> {
    local(&caller)?;
    let handle = app.clone();
    let gate = app.state::<manager::Manager>();
    let _guard = gate
        .gate
        .try_lock()
        .map_err(|_| "A font scan is already running.")?;
    tauri::async_runtime::spawn_blocking(move || manager::scan(&handle.state::<manager::Manager>()))
        .await
        .map_err(error)?
        .map_err(|e| format!("{e:#}"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreferenceChange {
    family: String,
    favorite: Option<bool>,
    pinned: Option<bool>,
    projects: Option<Vec<String>>,
    catalog: Option<catalog::CatalogFont>,
}

#[tauri::command]
async fn font_preview_check(
    caller: Webview,
    app: tauri::AppHandle,
    id: String,
    index: u32,
    sample: String,
) -> Result<manager::PreviewCheck, String> {
    local(&caller)?;
    if sample.chars().count() > 160 {
        return Err("Preview text is too long.".into());
    }
    let entry = manager::find(&app.state::<manager::Manager>(), &id).map_err(error)?;
    if !entry.faces.iter().any(|f| f.index == index) {
        return Err("Font face not found.".into());
    }
    let shared = app.state::<manager::Manager>();
    let _gate = shared.preview_gate.lock().await;
    tauri::async_runtime::spawn_blocking(move || manager::preview_check(&entry, index, &sample))
        .await
        .map_err(error)?
        .map_err(error)
}
#[tauri::command]
fn font_preference(
    caller: Webview,
    app: tauri::AppHandle,
    change: PreferenceChange,
) -> Result<Snapshot, String> {
    local(&caller)?;
    if change.family.trim().is_empty() || change.family.chars().count() > 256 {
        return Err("Invalid font family.".into());
    }
    if let Some(font) = &change.catalog {
        model::validate_id(&font.id).map_err(error)?;
        if !Url::parse(&font.page_url).is_ok_and(|u| website(&u) && u.path().ends_with(".font")) {
            return Err("Invalid font source.".into());
        }
    }
    if let Some(projects) = &change.projects {
        if projects.len() > 30
            || projects
                .iter()
                .any(|s| s.trim().is_empty() || s.chars().count() > 64)
        {
            return Err("Use project names with 1-64 characters.".into());
        }
    }
    let shared = app.state::<Shared>();
    let mut store = shared.store.lock().map_err(error)?;
    if store.data.preferences.len() >= 20000
        && !store
            .data
            .preferences
            .contains_key(&manager::family_key(&change.family))
    {
        return Err("The saved font list is full.".into());
    }
    let entry = store
        .data
        .preferences
        .entry(manager::family_key(&change.family))
        .or_default();
    entry.family = change.family;
    if let Some(favorite) = change.favorite {
        entry.favorite = favorite;
    }
    if let Some(pinned) = change.pinned {
        entry.pinned = pinned;
    }
    if let Some(projects) = change.projects {
        if projects.len() > 30
            || projects
                .iter()
                .any(|s| s.is_empty() || s.chars().count() > 64)
        {
            return Err("Use project names with 1–64 characters.".into());
        }
        entry.projects = projects;
    }
    if change.catalog.is_some() {
        entry.catalog = change.catalog;
    }
    let projects = store
        .data
        .preferences
        .values()
        .flat_map(|p| p.projects.clone())
        .collect::<std::collections::BTreeSet<_>>();
    store.data.projects = projects.into_iter().collect();
    store.save().map_err(error)?;
    let result = store.data.clone();
    drop(store);
    notify(&app);
    Ok(result)
}

#[tauri::command]
fn restore_history_pack(
    caller: Webview,
    app: tauri::AppHandle,
    pack_id: String,
) -> Result<Snapshot, String> {
    local(&caller)?;
    let shared = app.state::<Shared>();
    let mut store = shared.store.lock().map_err(error)?;
    let history = store
        .data
        .history
        .iter()
        .find(|h| h.pack_id == pack_id)
        .cloned()
        .ok_or("Download history entry not found.")?;
    store
        .add(&history.pack_id, &history.name, &history.license)
        .map_err(error)?;
    if let Some(p) = store.data.packs.iter_mut().find(|p| p.id == pack_id) {
        p.page_url = history.page_url;
        p.category = history.category;
    }
    store.save().map_err(error)?;
    let result = store.data.clone();
    drop(store);
    notify(&app);
    Ok(result)
}

#[tauri::command]
async fn uninstall_font(
    caller: Webview,
    app: tauri::AppHandle,
    id: String,
) -> Result<Snapshot, String> {
    local(&caller)?;
    let shared = app.state::<Shared>();
    let _operation = shared
        .operation
        .try_lock()
        .map_err(|_| "Wait for the current font operation to finish.")?;
    let index = app.state::<manager::Manager>();
    let _scan = index
        .gate
        .try_lock()
        .map_err(|_| "Wait for the font scan to finish.")?;
    let entry = manager::find(&index, &id).map_err(error)?;
    let root = shared.store.lock().map_err(error)?.root.clone();
    let removal =
        tauri::async_runtime::spawn_blocking(move || manager::prepare_removal(&entry, &root))
            .await
            .map_err(error)?
            .map_err(|e| format!("{e:#}"))?;
    {
        let mut store = shared.store.lock().map_err(error)?;
        store.data.removals.push(removal.clone());
        store.save().map_err(error)?;
    }
    let root = shared.store.lock().map_err(error)?.root.clone();
    let plan = removal.clone();
    let result = tauri::async_runtime::spawn_blocking(move || manager::apply_removal(&plan, &root))
        .await
        .map_err(error)?;
    {
        let mut store = shared.store.lock().map_err(error)?;
        if let Some(saved) = store.data.removals.iter_mut().find(|r| r.id == removal.id) {
            saved.applied = result.is_ok();
            saved.restored = false;
        }
        store.save().map_err(error)?;
    }
    notify(&app);
    result.map_err(|e| format!("{e:#}"))?;
    let result = shared.store.lock().map_err(error)?.data.clone();
    Ok(result)
}

#[tauri::command]
async fn restore_font(
    caller: Webview,
    app: tauri::AppHandle,
    removal_id: String,
) -> Result<Snapshot, String> {
    local(&caller)?;
    let shared = app.state::<Shared>();
    let _operation = shared
        .operation
        .try_lock()
        .map_err(|_| "Wait for the current font operation to finish.")?;
    let index = app.state::<manager::Manager>();
    let _scan = index
        .gate
        .try_lock()
        .map_err(|_| "Wait for the font scan to finish.")?;
    let (plan, root) = {
        let store = shared.store.lock().map_err(error)?;
        (
            store
                .data
                .removals
                .iter()
                .find(|r| r.id == removal_id && !r.restored)
                .cloned()
                .ok_or("Font backup not found.")?,
            store.root.clone(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || manager::restore(&plan, &root))
        .await
        .map_err(error)?
        .map_err(|e| format!("{e:#}"))?;
    let mut store = shared.store.lock().map_err(error)?;
    if let Some(r) = store.data.removals.iter_mut().find(|r| r.id == removal_id) {
        r.restored = true;
    }
    store.save().map_err(error)?;
    let result = store.data.clone();
    drop(store);
    notify(&app);
    Ok(result)
}

#[tauri::command]
fn font_quick_action(
    caller: Webview,
    app: tauri::AppHandle,
    id: Option<String>,
    action: String,
) -> Result<(), String> {
    local(&caller)?;
    if action == "windows" {
        return manager::windows_settings().map_err(error);
    }
    let entry = manager::find(
        &app.state::<manager::Manager>(),
        id.as_deref().unwrap_or(""),
    )
    .map_err(error)?;
    if action == "folder" {
        manager::open_folder(&entry).map_err(error)
    } else {
        Err("Unknown font action.".into())
    }
}

#[tauri::command]
async fn font_license(
    caller: Webview,
    app: tauri::AppHandle,
    pack_id: String,
) -> Result<String, String> {
    local(&caller)?;
    model::validate_id(&pack_id).map_err(error)?;
    let path = app
        .state::<Shared>()
        .store
        .lock()
        .map_err(error)?
        .cache_path(&pack_id);
    tauri::async_runtime::spawn_blocking(move || -> Result<String> {
        use std::io::Read;
        let file = std::fs::File::open(path).context("The ZIP is no longer cached. Download the pack again to read its licence files.")?;
        if file.metadata()?.len() > fonts::MAX_ZIP { bail!("This ZIP exceeds the cache size limit."); }
        let mut zip = zip::ZipArchive::new(file)?;
        let mut result = String::new();
        for i in 0..zip.len().min(512) {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().to_lowercase();
            if entry.is_dir() || entry.size() > 128 * 1024 || !(name.ends_with(".txt") || name.ends_with(".md")) { continue; }
            if result.len() > 256 * 1024 { break; }
            let label = entry.name().chars().filter(|c| !c.is_control()).take(200).collect::<String>();
            let mut bytes = Vec::new(); (&mut entry).take(128 * 1024 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > 128 * 1024 { continue; }
            result.push_str(&format!("{label}\n\n{}\n\n", String::from_utf8_lossy(&bytes)));
        }
        if result.is_empty() { bail!("No text licence or readme was included. Check the font's DaFont page or contact its author."); }
        Ok(result)
    }).await.map_err(error)?.map_err(|e| format!("{e:#}"))
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Change {
    Remove { ids: Vec<String> },
    Settings { settings: Settings },
    ClearCache,
}

#[tauri::command]
fn change(
    caller: Webview,
    app: tauri::AppHandle,
    state: tauri::State<Shared>,
    change: Change,
) -> Result<Snapshot, String> {
    local(&caller)?;
    let _gate = state
        .operation
        .try_lock()
        .map_err(|_| "Wait for the current download or install to finish.")?;
    let mut store = state.store.lock().map_err(error)?;
    let old_adblock = store.data.settings.adblock_enabled;
    match change {
        Change::Remove { ids } => {
            store.data.packs.retain(|p| !ids.contains(&p.id));
        }
        Change::Settings { settings } => {
            if !["light", "dark", "system"].contains(&settings.theme.as_str())
                || ![0, 3, 7, 14, 30].contains(&settings.retention_days)
            {
                return Err("Invalid settings.".into());
            }
            store.data.settings = settings;
            store.clear_cache(false).map_err(error)?;
        }
        Change::ClearCache => {
            store.clear_cache(true).map_err(error)?;
        }
    }
    store.save().map_err(error)?;
    let data = store.data.clone();
    let reload = old_adblock != data.settings.adblock_enabled;
    drop(store);
    sync_site(&app);
    if reload {
        if let Some(view) = app.get_webview("dafont") {
            let _ = view.reload();
        }
    }
    notify(&app);
    Ok(data)
}

fn update_pack(app: &tauri::AppHandle, id: &str, update: impl FnOnce(&mut Pack)) -> Result<()> {
    let shared = app.state::<Shared>();
    {
        let mut store = shared
            .store
            .lock()
            .map_err(|_| anyhow::anyhow!("State unavailable"))?;
        if let Some(pack) = store.data.packs.iter_mut().find(|p| p.id == id) {
            update(pack);
        }
        store.refresh_cache_totals()?;
        store.save()?;
    }
    notify(app);
    Ok(())
}

fn download_host(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && matches!(
            url.host_str(),
            Some("dl.dafont.com") | Some("www.dafont.com") | Some("dafont.com")
        )
}
async fn download(app: tauri::AppHandle, pack: Pack) -> Result<()> {
    use tokio::io::AsyncWriteExt;
    model::validate_id(&pack.id)?;
    let path = app
        .state::<Shared>()
        .store
        .lock()
        .unwrap()
        .cache_path(&pack.id);
    if pack.sha256.is_some() && path.exists() {
        let bytes = tokio::fs::read(&path).await?;
        if Some(fonts::digest(&bytes)) == pack.sha256 {
            let count = fonts::inspect_zip(&bytes)?.len();
            update_pack(&app, &pack.id, |p| {
                p.status = if p.installed_count > 0 {
                    "installed"
                } else {
                    "downloaded"
                }
                .into();
                p.font_count = count;
                p.error = None;
            })?;
            return Ok(());
        }
    }
    update_pack(&app, &pack.id, |p| {
        p.status = "downloading".into();
        p.error = None;
        p.bytes = 0;
        p.sha256 = None;
        p.download_total = None;
    })?;
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DafontBrowser/0.1")
        .timeout(std::time::Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !download_host(attempt.url()) {
                attempt.error("Download redirected outside DaFont")
            } else {
                attempt.follow()
            }
        }))
        .build()?;
    let response = client
        .get(format!("https://dl.dafont.com/dl/?f={}", pack.id))
        .header("Referer", &pack.page_url)
        .send()
        .await?
        .error_for_status()?;
    let total_bytes = response.content_length();
    update_pack(&app, &pack.id, |p| p.download_total = total_bytes)?;
    if response
        .content_length()
        .is_some_and(|n| n > fonts::MAX_ZIP)
    {
        bail!("This pack exceeds the 64 MB download limit.");
    }
    let temp = path.with_extension("part");
    let result = async {
        let mut output = tokio::fs::File::create(&temp).await?;
        let mut stream = response.bytes_stream();
        let mut count = 0u64;
        let mut last_progress = std::time::Instant::now();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            count += chunk.len() as u64;
            if count > fonts::MAX_ZIP {
                bail!("This pack exceeds the 64 MB download limit.");
            }
            output.write_all(&chunk).await?;
            if last_progress.elapsed().as_millis() > 300 {
                update_pack(&app, &pack.id, |p| p.bytes = count)?;
                last_progress = std::time::Instant::now();
            }
        }
        output.flush().await?;
        output.sync_all().await?;
        drop(output);
        update_pack(&app, &pack.id, |p| p.bytes = count)?;
        let bytes = tokio::fs::read(&temp).await?;
        let hash = fonts::digest(&bytes);
        let fonts =
            tauri::async_runtime::spawn_blocking(move || fonts::inspect_zip(&bytes)).await??;
        // Only promote a completely downloaded and validated ZIP into the cache.
        if path.exists() {
            tokio::fs::remove_file(&path).await?;
        }
        tokio::fs::rename(&temp, &path).await?;
        update_pack(&app, &pack.id, |p| {
            p.status = if p.installed_count > 0 {
                "installed"
            } else {
                "downloaded"
            }
            .into();
            p.downloaded_at = Some(model::now());
            p.bytes = count;
            p.sha256 = Some(hash);
            p.font_count = fonts.len();
            p.error = None;
        })?;
        {
            let shared = app.state::<Shared>();
            let mut store = shared
                .store
                .lock()
                .map_err(|_| anyhow::anyhow!("State unavailable"))?;
            if let Some(p) = store.data.packs.iter().find(|p| p.id == pack.id).cloned() {
                store.record_download(&p, true);
            }
            store.save()?;
        }
        Ok::<_, anyhow::Error>(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&temp).await;
    }
    result
}

async fn install_pack(app: tauri::AppHandle, pack: Pack) -> Result<()> {
    let path = app
        .state::<Shared>()
        .store
        .lock()
        .unwrap()
        .cache_path(&pack.id);
    let expected = pack
        .sha256
        .context("Download this pack before installing it.")?;
    update_pack(&app, &pack.id, |p| {
        p.status = "installing".into();
        p.error = None;
        p.processed_fonts = 0;
    })?;
    let progress_app = app.clone();
    let progress_id = pack.id.clone();
    let (count, skipped, mut receipts) = tauri::async_runtime::spawn_blocking(
        move || -> Result<(usize, usize, Vec<model::Installation>)> {
            let bytes = std::fs::read(path)
                .context("The cached ZIP is missing. Download the pack again.")?;
            if fonts::digest(&bytes) != expected {
                bail!("The cached ZIP has changed. Download it again before installing.");
            }
            let fonts = fonts::inspect_zip(&bytes)?;
            fonts::install_with_progress(&fonts, |done, total| {
                let _ = update_pack(&progress_app, &progress_id, |p| {
                    p.processed_fonts = done;
                    p.font_count = total;
                });
            })
        },
    )
    .await??;
    update_pack(&app, &pack.id, |p| {
        p.status = "installed".into();
        p.installed_count = count + skipped;
        if count > 0 {
            p.installed_at = Some(model::now());
        }
        p.processed_fonts = p.font_count;
        p.error = if skipped > 0 {
            Some(format!("{count} installed; {skipped} existing fonts kept."))
        } else {
            None
        };
    })?;
    {
        let shared = app.state::<Shared>();
        let mut store = shared
            .store
            .lock()
            .map_err(|_| anyhow::anyhow!("State unavailable"))?;
        for r in &mut receipts {
            r.pack_id = pack.id.clone();
        }
        store.data.installations.extend(receipts);
        let date = store
            .data
            .packs
            .iter()
            .find(|p| p.id == pack.id)
            .and_then(|p| p.installed_at);
        if let Some(history) = store.data.history.iter_mut().find(|h| h.pack_id == pack.id) {
            if date.is_some() {
                history.installed_at = date;
            }
        }
        store.save()?;
    }
    Ok(())
}

#[tauri::command]
async fn run_batch(
    caller: Webview,
    app: tauri::AppHandle,
    state: tauri::State<'_, Shared>,
    ids: Vec<String>,
    action: String,
) -> Result<(), String> {
    local(&caller)?;
    if action != "download" && action != "install" {
        return Err("Unknown operation.".into());
    }
    let _gate = state
        .operation
        .try_lock()
        .map_err(|_| "An operation is already running.")?;
    let packs = state
        .store
        .lock()
        .map_err(error)?
        .data
        .packs
        .iter()
        .filter(|p| ids.contains(&p.id))
        .cloned()
        .collect::<Vec<_>>();
    {
        let mut store = state.store.lock().map_err(error)?;
        store.data.operation = Some(model::Operation {
            action: action.clone(),
            ids: packs.iter().map(|p| p.id.clone()).collect(),
            completed: 0,
            total: packs.len(),
            errors: 0,
            running: true,
        });
        store.save().map_err(error)?;
    }
    notify(&app);
    let concurrency = if action == "download" { 3 } else { 1 };
    futures_util::stream::iter(packs.into_iter().map(|pack| {
        let app = app.clone();
        let action = action.clone();
        async move {
            let id = pack.id.clone();
            let result = if action == "download" {
                download(app.clone(), pack).await
            } else {
                install_pack(app.clone(), pack).await
            };
            let failed = result.is_err();
            if let Err(e) = result {
                let _ = update_pack(&app, &id, |p| {
                    p.status = "error".into();
                    p.error = Some(format!("{e:#}"));
                });
            }
            {
                let shared = app.state::<Shared>();
                let mut store = shared.store.lock().unwrap();
                if let Some(operation) = &mut store.data.operation {
                    operation.completed += 1;
                    if failed {
                        operation.errors += 1;
                    }
                }
                let _ = store.save();
            }
            notify(&app);
        }
    }))
    .buffer_unordered(concurrency)
    .collect::<Vec<_>>()
    .await;
    {
        let mut store = state.store.lock().map_err(error)?;
        if let Some(operation) = &mut store.data.operation {
            operation.running = false;
        }
        store.save().map_err(error)?;
    }
    notify(&app);
    sync_site(&app);
    Ok(())
}

fn website(url: &Url) -> bool {
    url.scheme() == "https"
        && matches!(url.host_str(), Some("www.dafont.com") | Some("dafont.com"))
        && url.port_or_known_default() == Some(443)
}
fn sync_site(app: &tauri::AppHandle) {
    let _ = app.emit_to(
        "main",
        "adblock-count",
        app.state::<Shared>()
            .blocked
            .load(std::sync::atomic::Ordering::Relaxed),
    );
    if let Some(view) = app.get_webview("dafont") {
        let shared = app.state::<Shared>();
        let store = shared.store.lock().unwrap();
        let ids = store
            .data
            .packs
            .iter()
            .map(|p| p.id.clone())
            .collect::<Vec<_>>();
        let _ = view.eval(format!(
            "window.__dafontBrowserSync?.({}, {}, {})",
            serde_json::to_string(&store.data.settings.theme).unwrap(),
            serde_json::to_string(&ids).unwrap(),
            store.data.settings.adblock_enabled
        ));
    }
}
fn add_from_url(app: &tauri::AppHandle, url: &Url) {
    let id = if url.scheme() == "dafont-cart" {
        url.path().trim_start_matches('/').to_string()
    } else {
        url.query_pairs()
            .find(|(k, _)| k == "f")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default()
    };
    let name = url
        .query_pairs()
        .find(|(k, _)| k == "name")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| id.replace('_', " "));
    let license = url
        .query_pairs()
        .find(|(k, _)| k == "license")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    let result = app
        .state::<Shared>()
        .store
        .lock()
        .unwrap()
        .add(&id, &name, &license);
    if result.is_ok() {
        notify(app);
        sync_site(app);
    } else {
        let _ = app.emit_to("main", "browser-error", result.unwrap_err().to_string());
    }
}

#[derive(Deserialize)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
#[derive(Serialize, Clone)]
struct Navigation {
    url: String,
    loading: bool,
}

#[tauri::command]
async fn browser_init(
    caller: Webview,
    app: tauri::AppHandle,
    bounds: Bounds,
) -> Result<(), String> {
    local(&caller)?;
    if app.get_webview("dafont").is_some() {
        return Ok(());
    }
    let on_nav = app.clone();
    let on_load = app.clone();
    let on_download = app.clone();
    let builder = tauri::webview::WebviewBuilder::new(
        "dafont",
        WebviewUrl::External(Url::parse("about:blank").unwrap()),
    )
    .initialization_script(include_str!("../../src/website.js"))
    .on_navigation(move |url| {
        if url.scheme() == "dafont-cart" || (download_host(url) && url.path() == "/dl/") {
            add_from_url(&on_nav, url);
            return false;
        }
        website(url) || url.as_str() == "about:blank"
    })
    .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
    .on_download(move |_, event| {
        if let tauri::webview::DownloadEvent::Requested { url, .. } = event {
            if download_host(&url) {
                add_from_url(&on_download, &url);
            }
        }
        false
    })
    .on_page_load(move |_, payload| {
        let loading = matches!(payload.event(), tauri::webview::PageLoadEvent::Started);
        let _ = on_load.emit_to(
            "main",
            "browser-navigation",
            Navigation {
                url: payload.url().to_string(),
                loading,
            },
        );
        if !loading {
            sync_site(&on_load);
        }
    });
    let window = app.get_window("main").ok_or("Window unavailable")?;
    let view = window
        .add_child(
            builder,
            tauri::LogicalPosition::new(bounds.x, bounds.y),
            tauri::LogicalSize::new(bounds.width.max(1.0), bounds.height.max(1.0)),
        )
        .map_err(error)?;
    adblock::attach(&view, app.clone()).await.map_err(error)?;
    view.navigate(Url::parse("https://www.dafont.com/").unwrap())
        .map_err(error)?;
    Ok(())
}

#[tauri::command]
async fn browser_action(
    caller: Webview,
    app: tauri::AppHandle,
    action: String,
    url: Option<String>,
    bounds: Option<Bounds>,
    visible: Option<bool>,
) -> Result<(), String> {
    local(&caller)?;
    let view = app
        .get_webview("dafont")
        .ok_or("DaFont is still starting. Please try again.")?;
    match action.as_str() {
        "close" => view.close(),
        "back" => view.eval("history.back()"),
        "forward" => view.eval("history.forward()"),
        "reload" => view.reload(),
        "navigate" => {
            let url =
                Url::parse(url.as_deref().unwrap_or("https://www.dafont.com/")).map_err(error)?;
            if !website(&url) {
                return Err("This app only browses dafont.com addresses.".into());
            }
            view.navigate(url)
        }
        "layout" => {
            if let Some(b) = bounds {
                view.set_position(tauri::LogicalPosition::new(b.x, b.y))
                    .map_err(error)?;
                view.set_size(tauri::LogicalSize::new(b.width.max(1.0), b.height.max(1.0)))
                    .map_err(error)?;
            }
            if visible.unwrap_or(true) {
                view.show()
            } else {
                view.hide()
            }
        }
        "theme" => {
            sync_site(&app);
            Ok(())
        }
        _ => return Err("Unknown browser action".into()),
    }
    .map_err(error)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let data_root = if cfg!(debug_assertions) {
                std::env::var_os("DAFONT_BROWSER_TEST_DATA")
                    .map(std::path::PathBuf::from)
                    .unwrap_or(app.path().app_local_data_dir()?)
            } else {
                app.path().app_local_data_dir()?
            };
            let store = Store::open(data_root)?;
            app.manage(catalog::Catalog::new()?);
            app.manage(manager::Manager::default());
            app.manage(Shared {
                store: Arc::new(Mutex::new(store)),
                operation: Arc::new(tokio::sync::Mutex::new(())),
                blocked: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            });
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                    let shared = handle.state::<Shared>();
                    if let Ok(_gate) = shared.operation.try_lock() {
                        if let Ok(mut store) = shared.store.lock() {
                            let _ = store.clear_cache(false);
                        }
                        notify(&handle);
                    };
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan_fonts,
            font_preview_check,
            font_preference,
            restore_history_pack,
            uninstall_font,
            restore_font,
            font_quick_action,
            font_license,
            catalog_page,
            catalog_categories,
            catalog_preview,
            catalog_preview_fallbacks,
            collect_font,
            snapshot,
            change,
            run_batch,
            browser_init,
            browser_action
        ])
        .run(tauri::generate_context!())
        .expect("Could not start Dafont Browser");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_allowlist_rejects_lookalikes_and_plain_http() {
        for u in [
            "https://dafont.com.evil.test/a",
            "http://www.dafont.com/",
            "https://www.dafont.com:444/",
            "file:///c:/test",
        ] {
            assert!(!website(&Url::parse(u).unwrap()));
        }
        assert!(website(
            &Url::parse("https://www.dafont.com/top.php").unwrap()
        ));
        assert!(!download_host(
            &Url::parse("https://evil.test/dl/?f=x").unwrap()
        ));
    }
}

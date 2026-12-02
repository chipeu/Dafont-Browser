use url::Url;

// Compact, local domain rules. Match whole domains and subdomains, never substrings.
const BLOCKED: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googletagservices.com",
    "googleadservices.com",
    "googletagmanager.com",
    "google-analytics.com",
    "amazon-adsystem.com",
    "adnxs.com",
    "adsrvr.org",
    "criteo.com",
    "criteo.net",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "smartadserver.com",
    "adform.net",
    "yieldmo.com",
    "sharethrough.com",
    "bidswitch.net",
    "3lift.com",
    "indexww.com",
    "lijit.com",
    "sovrn.com",
    "quantserve.com",
    "scorecardresearch.com",
    "taboola.com",
    "outbrain.com",
    "ad.gt",
    "ad-delivery.net",
    "adsafeprotected.com",
    "moatads.com",
    "a-mo.net",
    "adservice.google.com",
    "pagead2.googlesyndication.com",
];
pub fn blocked(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    BLOCKED.iter().any(|domain| {
        host == *domain
            || host
                .strip_suffix(domain)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

#[cfg(windows)]
pub async fn attach(view: &tauri::Webview, app: tauri::AppHandle) -> anyhow::Result<()> {
    use tauri::{Emitter, Manager};
    use webview2_com::{
        take_pwstr, Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
    };
    use windows::core::{w, PWSTR};
    let (tx, rx) = tokio::sync::oneshot::channel();
    view.with_webview(move |platform| {
        let result = (|| -> windows::core::Result<()> {
            unsafe {
                let core = platform.controller().CoreWebView2()?;
                let environment = platform.environment();
                core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
                let filter_app = app.clone();
                let mut token = 0;
                core.add_WebResourceRequested(
                    &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else {
                            return Ok(());
                        };
                        let request = args.Request()?;
                        let mut raw = PWSTR::null();
                        request.Uri(&mut raw)?;
                        let uri = take_pwstr(raw);
                        let shared = filter_app.state::<crate::Shared>();
                        let enabled = shared
                            .store
                            .lock()
                            .map(|s| s.data.settings.adblock_enabled)
                            .unwrap_or(true);
                        if enabled && blocked(&uri) {
                            let response = environment.CreateWebResourceResponse(
                                None,
                                204,
                                w!("Blocked by Dafont Browser"),
                                w!("Content-Type: text/plain\r\nCache-Control: no-store\r\n"),
                            )?;
                            args.SetResponse(&response)?;
                            let count = shared
                                .blocked
                                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                                + 1;
                            let _ = filter_app.emit_to("main", "adblock-count", count);
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                // A deliberately narrow message bridge. The website can add to the cart only.
                let message_app = app.clone();
                core.add_WebMessageReceived(
                    &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else {
                            return Ok(());
                        };
                        let mut raw = PWSTR::null();
                        args.Source(&mut raw)?;
                        let source = take_pwstr(raw);
                        if !Url::parse(&source).is_ok_and(|u| crate::website(&u)) {
                            return Ok(());
                        }
                        let mut raw = PWSTR::null();
                        if args.TryGetWebMessageAsString(&mut raw).is_err() {
                            return Ok(());
                        }
                        let message = take_pwstr(raw);
                        if message.len() > 4096 {
                            return Ok(());
                        }
                        let Ok(value) = serde_json::from_str::<serde_json::Value>(&message) else {
                            return Ok(());
                        };
                        if value.get("dafontBrowser").and_then(|v| v.as_str()) != Some("add") {
                            return Ok(());
                        }
                        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
                        let name = value.get("name").and_then(|v| v.as_str()).unwrap_or(id);
                        let license = value.get("license").and_then(|v| v.as_str()).unwrap_or("");
                        let result = message_app
                            .state::<crate::Shared>()
                            .store
                            .lock()
                            .unwrap()
                            .add(id, name, license);
                        if let Err(e) = result {
                            let _ = message_app.emit_to("main", "browser-error", e.to_string());
                        } else {
                            crate::notify(&message_app);
                            crate::sync_site(&message_app);
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                Ok(())
            }
        })();
        let _ = tx.send(result.map_err(|e| e.to_string()));
    })?;
    rx.await
        .map_err(|e| anyhow::anyhow!(e))?
        .map_err(|e| anyhow::anyhow!(e))
}

#[cfg(not(windows))]
pub async fn attach(_: &tauri::Webview, _: tauri::AppHandle) -> anyhow::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_ad_networks_without_blocking_fonts_or_lookalikes() {
        assert!(blocked(
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js"
        ));
        assert!(blocked("https://pagead2.googlesyndication.com/pagead/ads"));
        for url in [
            "https://www.dafont.com/",
            "https://dl.dafont.com/dl/?f=x",
            "https://www.dafont.com/img/preview/a.png",
            "https://notdoubleclick.net/file",
            "https://doubleclick.net.safe.example/file",
            "https://challenges.cloudflare.com/",
        ] {
            assert!(!blocked(url), "{url}");
        }
    }
}

# Verification

Checked on the development Windows PC on 2026-12-03.

## Automated checks

- Rust tests cover cart persistence/deduplication, cache expiry/manual clearing, identifier safety, download host restrictions, ad-block domain boundaries, unsafe/malformed ZIPs and sfnt integrity. Catalogue tests cover query encoding, preview URL restrictions, highlighted search results and empty searches. Opt-in fixtures verify live listing and category markup.
- The Windows installer integration test uses a temporary directory, separate test registry key, and process-private GDI fonts. It checks single and batch installation, duplicate skipping, exact byte preservation, and rollback after Windows rejects a damaged font. It does not install into the user's font library.
- Playwright runs in installed Edge. Tests cover preview behavior, DaFont button injection, selective dark styling, new-pack selection, byte/count-driven progress values, unknown download sizes, and settings. Catalogue tests cover categories, searching, pagination, custom text, local resizing without extra requests, collection actions, error recovery, inertia cancellation and reduced motion.
- Desktop smoke tests collected and downloaded real DaFont packs and checked both themes. Test font packs remain unbundled local artifacts.
- The ad-block smoke test observed a local HTTP 204 for a known ad-network request and verified that DaFont cannot call privileged app commands.

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Optional real-pack validation

Download a sample from DaFont to `artifacts/bebas_neue.zip`, then:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml -- --include-ignored
```

Font packs remain outside Git and distributable files.

## Optional desktop smoke tests

Run `npm run dev`, build a debug executable, then launch it with isolated app data and WebView2 debugging:

```powershell
cargo build --manifest-path src-tauri/Cargo.toml
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9227'
$env:DAFONT_BROWSER_TEST_DATA = "$PWD/artifacts/runtime-data"
& './src-tauri/target/debug/dafont-browser.exe'
```

In another terminal:

```powershell
node scripts/desktop-smoke.mjs
node scripts/verify-adblock.mjs
```

The first script browses live catalogue pages, changes previews, tests categories/search/pagination/empty results, collects fonts, and downloads Bebas Neue without installing it. Repeated runs reuse cached packs and may collect newly listed fonts. The second opens the original-site fallback, checks request blocking and IPC isolation, then verifies that closing it returns to one webview. `DAFONT_BROWSER_TEST_DATA` works in debug builds only. Clear these environment variables before ordinary app use.

## Scope

The executable and installer target x64 Windows 10/11. Current-PC testing does not substitute for a matrix of older Windows 10 releases or offline WebView2 installation environments. DaFont markup and third-party font quality can change; the site adapter and blocker rules may need updates.

## Font manager and history (0.3.0)

`cargo test` adds history migration/persistence after cache and collection clearing, missing/damaged font visibility, a read-only native Windows/TTC inventory, and an isolated uninstall/restore transaction. The transaction uses a temporary font directory and a separate `HKCU\Software\DafontBrowserTests` key. It verifies byte preservation, changed-source refusal, registration conflict refusal, idempotent restore and tampered-backup refusal. It never uninstalls a user's font.

`npm test` covers family grouping, real browser local previews, text/size, favourite/pin colours, projects, comparison, duplicates, broken-file details and cancelling uninstall, history without cached ZIPs, light/dark and 900x600 layouts. Mocked fixtures do not modify Windows fonts.

`node scripts/manager-smoke.mjs` attaches to the debug app on port 9227, scans this PC's real fonts and verifies local previews, custom text/size, health filters and refresh. It writes screenshots and a report under ignored review/artifacts directories. No uninstall/restore/installation command is invoked. Run with isolated `DAFONT_BROWSER_TEST_DATA`, as above. Native tests require the user context for Windows registry access; a restricted sandbox may deny the private test key.

Health regression tests additionally cover Windows DirectWrite face/metric loading, unregistered non-font false positives, missing sample characters and browser-only preview failures. These are reported independently.

Preview fallback regressions cover supported image signatures, rejecting non-image responses, nested image markup, deduplicating safe detail-page sources, custom-image failure recovering through the original image or detail page, and image decoding failures with Retry/View on DaFont recovery.

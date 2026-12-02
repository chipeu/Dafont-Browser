# Verification

Checked on the development Windows PC on 2026-12-03.

## Automated checks

- Rust tests cover cart persistence/deduplication, cache expiry/manual clearing, identifier safety, download host restrictions, ad-block domain boundaries, unsafe/malformed ZIPs and sfnt integrity.
- The Windows installer integration test uses a temporary directory, separate test registry key, and process-private GDI fonts. It checks single and batch installation, duplicate skipping, exact byte preservation, and rollback after Windows rejects a damaged font. It does not install into the user's font library.
- Playwright runs in installed Edge. Tests cover preview behavior, DaFont button injection, selective dark styling, new-pack selection, byte/count-driven progress values, unknown download sizes, and settings.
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

The first script collects a couple of packs from the current DaFont home page and downloads them; it never installs fonts. Repeated runs reuse cached packs and may collect newly listed fonts. The second checks request blocking and IPC isolation. `DAFONT_BROWSER_TEST_DATA` works in debug builds only. Clear these environment variables before ordinary app use.

## Scope

The executable and installer target x64 Windows 10/11. Current-PC testing does not substitute for a matrix of older Windows 10 releases or offline WebView2 installation environments. DaFont markup and third-party font quality can change; the site adapter and blocker rules may need updates.

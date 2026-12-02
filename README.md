# Dafont Browser

A lightweight Windows 10/11 app for collecting DaFont fonts, downloading ZIP packs in a batch, and installing them when you choose.

Built from [DFIS by egoistpizza](https://github.com/egoistpizza/DFIS). Rust and Tauri desktop core, React and shadcn/ui controls, and the system WebView2 runtime instead of a bundled Chromium browser.

## Use it

1. Browse DaFont through the custom catalogue: choose a category or search, then set your preview text and size.
2. Click **Add to collection** beside fonts you want. Remove unwanted packs from the collection.
3. Select one or several packs and click **Download**. Progress appears for each pack and the batch.
4. After downloading, click **Install selected**, or **Install pack** for one family.

Downloading never starts installation. Any downloadable DaFont pack can be collected; font licences still apply and are shown where available.

## Appearance, ads and cache

Settings offers Light, Dark and System appearance and optional inertia scrolling. Reduced-motion preferences take priority. The category sidebar, search, sorting and pagination use DaFont listings; preview text updates are debounced, and resizing previews uses cached images without network requests. Detailed explanations live under Settings → Help.

The catalogue fetches only listing pages and preview images, without running site scripts or loading advertising. **Open DaFont** opens the original site when needed; returning to the catalogue closes that extra webview. Its built-in ad blocker is enabled by default. It blocks a compact local list of known advertising/tracking domains at the WebView2 request layer and hides ad spaces. The header shows requests blocked this session. You can turn it off in Settings. This is a site-focused blocker, not a full browser-extension filter-list engine.

ZIPs stay in the app cache. Choose 3, 7, 14 or 30 days, or Never. Default: seven days. Expiration runs on startup, hourly while running, and when retention changes. **Clear cache** removes downloaded ZIPs, including packs removed from the collection; installed fonts remain installed. Removing a collection entry alone keeps its ZIP until clearing or expiration. Adding it again reuses a valid cached pack.

## Font installation

- Installs for the current Windows account; no administrator access needed.
- Checks ZIP CRCs, archive paths and size limits, sfnt table bounds/checksums, and the font parser result.
- Rechecks the cached ZIP's SHA-256 before installing.
- Copies original font bytes without converting or rewriting them, then verifies the copy.
- Keeps existing fonts with the same registered full name instead of overwriting them.
- Registers with Windows and rolls back files and registrations added by a pack if a font fails to install.

Validation reduces the risk of damaged files; it cannot guarantee every third-party font renders perfectly. Restart an already-open design app if new fonts do not appear immediately.

## Install or run

Build outputs:

- Installer: `src-tauri/target/release/bundle/nsis/Dafont Browser_0.2.0_x64-setup.exe`
- Standalone executable: `src-tauri/target/release/dafont-browser.exe`

Targets x64 Windows 10/11. Per-user font installation requires Windows 10 version 1809 or newer. Microsoft Edge WebView2 Runtime is required; the installer can download it if missing. The executable is unsigned. No font packs are bundled.

App data: `%LOCALAPPDATA%\com.dafontbrowser.desktop`. Installed fonts: `%LOCALAPPDATA%\Microsoft\Windows\Fonts`. Uninstalling the app does not remove installed fonts.

## Develop

Requirements: Rust MSVC toolchain, Microsoft C++ Build Tools, Node.js 20+, and WebView2 Runtime.

```powershell
npm ci
npm run desktop
```

```powershell
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run package
```

`npm run dev` previews the interface in a browser; native features work in the desktop app. See [docs/TESTING.md](docs/TESTING.md) for optional real-app checks.

## Licence and attribution

GPL-3.0. Original DFIS copyright 2025 egoistpizza. Its original script and README are preserved in `dfis.py` and `docs/DFIS-README.md`. shadcn/ui adaptations are MIT licensed; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

This is an independent app and is not affiliated with DaFont.

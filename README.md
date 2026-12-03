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

## History and Manage

**Downloads → History** keeps the last download, count and known install date for each pack after clearing ZIPs or removing collection entries. Download again restores the pack to the collection.

**Manage** scans Windows font registrations for your account and all users, plus Windows font folders. It groups styles by family, including TTC/OTC faces. Search, preview custom text at 24–96px, compare up to four families, save comma-separated project names in Details, and filter by type, location, health, favourites or pins. Hearts turn red and pins turn yellow/gold. Pinned families stay first. Exact file copies appear in Duplicates; deletion remains your choice.

Details shows paths, known dates, source and cached licence/readme files when associated with a download. Install dates are recorded for new installations made by this version; previous dates remain unknown. File timestamps are not represented as install dates.

**Needs attention** separates broken/missing files, validation warnings, preview errors and formats the scanner cannot verify. Unsupported formats are neutral and excluded from the default attention results. All fonts shows registered fonts; the location selector also exposes unregistered files separately. Unregistered files with an unknown header are not labelled as broken installed fonts. Windows DirectWrite checks whether each supported face can load and provide sampled glyph metrics. Preview text marks missing characters separately from file corruption. It is a structural check, not a guarantee that every glyph renders correctly. Unregistered files are shown too. Local previews report unavailable if Windows cannot supply the font.

Per-user fonts inside your Windows account font folder can be explicitly uninstalled. A verified backup and registry journal are written first. **Removed → Restore** restores previous bytes and registrations while preserving conflicting existing fonts. Backups are separate from ZIP retention. Fonts in Windows/all-user or external locations open Windows Settings. Use **Fix in Windows** to reinstall a verified original; damaged font bytes are never rewritten automatically. Close apps using a font before uninstalling it.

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

- Installer: `src-tauri/target/release/bundle/nsis/Dafont Browser_0.3.1_x64-setup.exe`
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

Preview recovery: unavailable or undecodable images fall back to the original DaFont specimen, then preview URLs read from the font detail page. Custom text is retained when a working dynamic renderer is available; original or previous images are labelled. PNG, JPEG, GIF and WebP responses are supported. No font ZIP is downloaded for this fallback.

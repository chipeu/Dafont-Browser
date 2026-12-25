# Dafont Browser

A lightweight Windows app for browsing DaFont, collecting fonts, downloading ZIP packs together, and installing them when you choose.

**[Download Windows installer](https://github.com/chipeu/Dafont-Browser/releases/latest/download/Dafont-Browser-Setup.exe)** · [Portable executable](https://github.com/chipeu/Dafont-Browser/releases/latest/download/Dafont-Browser.exe) · [All releases](https://github.com/chipeu/Dafont-Browser/releases)

![Dafont Browser in dark mode, with font previews and a collection on the right](docs/screenshots/browse-dark.png)

## Install

1. Download **Dafont-Browser-Setup.exe** from the [latest release](https://github.com/chipeu/Dafont-Browser/releases/latest).
2. Run the installer. It installs for your Windows account and creates a Start menu entry.
3. Open **Dafont Browser** and start browsing.

Requires **Windows 10 version 1809 or later, or Windows 11, on x64**. Microsoft Edge WebView2 Runtime is required; the installer can download it if missing. The installer and executable are unsigned. Release downloads include `SHA256SUMS.txt` so you can check file hashes.

The portable executable runs without installing the app, but still uses the normal app data folder. No font packs are bundled with either download.

## Browse, collect, download, install

1. **Find fonts.** Choose a category in the sidebar or use the search bar. Set your preview text and size; choose recently added or most downloaded ordering.
2. **Build your collection.** Click **Add to collection** beside a font. The collection stays on the right. Remove unwanted packs with the **×** button.
3. **Download your selection.** Tick one or several packs, then click **Download**. Per-pack and batch progress show the download status.
4. **Install when ready.** After downloading, click **Install selected**, or **Install pack** for an individual family. Installation has its own progress indicator.

Download and Install are separate actions. Any downloadable DaFont pack can be collected; personal-use, commercial-use and other licence restrictions remain those of the font's author.

If an image fails, the app tries the original specimen and fresh preview links from the font's DaFont page. **Original preview** and **Previous preview** identify images that do not reflect your current custom text. If recovery fails, use **Retry** or **View on DaFont**. Preview recovery does not download a font ZIP.

## Downloads and History

**Downloads → Current** shows the packs in your collection and their status. Install a downloaded pack from this view or from the collection.

**Downloads → History** keeps each pack's latest download date, download count and known install date. History stays available after removing a collection entry or clearing its ZIP. **Download again** returns the pack to your collection and downloads it if needed; a valid cached ZIP can be reused.

![Download history with dates, size and a Download again action](docs/screenshots/history.png)

## Manage installed fonts

**Manage** reads the Windows font library for your account and all users. It groups styles by family, including TTC/OTC collections.

- Search installed families and change the preview text or size.
- Click the **heart** to favourite a family; it turns red. Click the **pin** to keep a family first; it turns yellow/gold.
- Select up to four families with the checkboxes, then click **Compare**.
- Open **Details** to see file paths and known download/install dates. Add comma-separated project names and click **Save**, then use the project filter to find those families again.
- Filter by type or location, or sort by name, last download or last installation. Earlier installation dates remain **Unknown**; file timestamps are not presented as install dates.
- **Duplicates** identifies files with matching bytes. Removal remains your choice.

![Installed font families with custom previews, a red favourite heart and a yellow pin](docs/screenshots/manage.png)

**Needs attention** distinguishes broken or missing files, validation warnings, checked preview failures and unverified formats. Unsupported legacy formats are neutral. The location filter exposes unregistered files separately from the default installed-font list. Missing characters in a sample are marked separately from file corruption.

Checks include file structure, checksums and Windows DirectWrite face loading with sampled glyph metrics. They reduce uncertainty but cannot guarantee that every glyph in a third-party font renders correctly.

### Uninstall and restore

1. Open a family's **Details**, find the file and choose **Uninstall**.
2. Review the affected styles and confirm. The app writes an integrity-checked backup and registry journal before removing a supported per-user font.
3. To undo a removal, open **Manage → Removed → Restore**. Restore keeps conflicting existing files or registrations intact.

Close apps using a font before uninstalling it. Windows, all-user and externally stored fonts open **Windows settings**. **Fix in Windows** lets you reinstall a verified original; Dafont Browser does not rewrite damaged font bytes automatically. Font backups are separate from ZIP retention.

## Settings

- **Appearance:** Light, Dark or System.
- **Smooth scrolling:** optional mouse-wheel inertia; reduced-motion preferences take priority.
- **Block ads and trackers:** enabled by default for the original-site browser.
- **ZIP retention:** clear after 3, 7, 14 or 30 days, or choose Never. The default is seven days.
- **Clear cache:** delete downloaded ZIPs while keeping installed fonts and History.
- **Help:** details about previews, installation, font health and cache behaviour.

Expiration is checked on startup, hourly while running, and when retention changes. Removing a pack from the collection keeps its ZIP until clearing or expiration. Adding it again reuses a valid cached pack.

<details>
<summary>Light mode and Settings screenshots</summary>

![Dafont Browser's light appearance](docs/screenshots/browse-light.png)

![Appearance, scrolling, ad blocking and ZIP retention settings](docs/screenshots/settings.png)

</details>

## How it works

The desktop core uses **Rust and Tauri**, with **React and shadcn/ui** controls and the system WebView2 runtime. It does not bundle Chromium.

The custom catalogue fetches listing pages and preview images without loading site scripts or advertising. Preview text is debounced; resizing a loaded preview makes no extra image requests. **Open DaFont** opens the original site when needed, and returning to the catalogue closes that extra webview.

The original-site browser blocks a compact local list of advertising/tracking domains at the WebView2 request layer and hides ad spaces. It is a site-focused blocker rather than a full browser-extension filter engine.

Font installation is per-user and needs no administrator access. The app checks ZIP paths, CRCs and size limits; validates supported font structures and table checksums; rechecks the cached ZIP's SHA-256; and preserves the original font bytes. Existing registered fonts are kept. If a pack installation fails, files and registrations added by that pack are rolled back.

App data: `%LOCALAPPDATA%\com.dafontbrowser.desktop`

Installed per-user fonts: `%LOCALAPPDATA%\Microsoft\Windows\Fonts`

Restart an already-open design app if newly installed fonts do not appear. Uninstalling Dafont Browser does not remove the fonts you installed with it.

## Develop

Requirements: Rust MSVC toolchain, Microsoft C++ Build Tools, Node.js 20+ and WebView2 Runtime.

```powershell
npm ci
npm run desktop
```

Build and verify:

```powershell
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run package
```

`npm run dev` previews the interface in a browser; native features require the desktop app. See [testing notes](docs/TESTING.md) for isolated Windows tests and real-app checks.

Build outputs:

- Installer: `src-tauri/target/release/bundle/nsis/Dafont Browser_0.3.1_x64-setup.exe`
- Executable: `src-tauri/target/release/dafont-browser.exe`

## Licence and credits

GPL-3.0. Built from [DFIS by egoistpizza](https://github.com/egoistpizza/DFIS), copyright 2025 egoistpizza. The original script and README are preserved in `dfis.py` and [docs/DFIS-README.md](docs/DFIS-README.md). shadcn/ui adaptations are MIT licensed; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

This independent app is not affiliated with DaFont. Font licences remain with their respective authors.

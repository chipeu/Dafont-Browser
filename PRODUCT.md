# Dafont Browser

<!-- impeccable:product-schema 1 -->

## Platform
web

## Stack
Delegated by the user, with Rust preferred: Tauri 2, system WebView2, React, TypeScript, Tailwind and shadcn/ui. Windows 10 desktop application.

## Users
The owner of this Windows 10 PC, collecting multiple downloadable DaFont font packs without repeating the download and install workflow.

## Product Purpose
Browse DaFont through the app's own catalogue, collect fonts in a removable collection, batch download their ZIP packs, then explicitly install one or multiple downloaded packs. The original website is available as an on-demand fallback.

## Capabilities and Constraints
- Application name: Dafont Browser.
- Custom catalogue with DaFont category sidebar, search, sorting, pagination, sample text and a 24–96px preview-size control. The collection remains on the right.
- Preview images are supplied by DaFont. The size slider scales cached high-resolution images locally; custom text is debounced. The catalogue renders no site scripts or advertising.
- Lightweight inertia for coarse mouse-wheel steps; keyboard/pointer input cancels it, small precision deltas retain native handling, and reduced motion disables it. A Settings switch is provided.
- Any downloadable DaFont pack is eligible; preserve licence information without filtering by commercial-use permissions.
- Download and Install are separate actions. Install for the current Windows account; no elevation required.
- Preserve original font bytes, validate downloads and fonts, and never overwrite existing fonts. Validation reduces risk but cannot guarantee every third-party font is flawless.
- Keep ZIPs in app cache until manually cleared or expired. Default retention is an implementation choice of seven days, with Never and other durations available in Settings.
- Persistent cart. Per-pack download failures and retry. One or multiple pack selection.
- Built-in ad blocker for DaFont, enabled by default, with a Settings switch. Block known advertising and tracking domains before requests reach the network and hide their empty spaces.
- Per-pack and batch progress bars while downloading and installing. Use real byte totals where supplied and processed font counts for installation.
- Light and dark appearance in Settings, including a readable forced dark mode for the embedded DaFont site.
- App should remain lightweight: use the Windows browser runtime rather than ship Chromium.

## Brand Commitments
Use shadcn/ui components, styling, labels, and direct, calm tone where appropriate. DaFont supplies content and previews inside the app's consistent interface. Additional explanations belong under Settings → Help.
Use concise interface copy and “Add to collection” terminology. Avoid repeated instructions and promotional empty-state messages.

## Evidence on Hand
Original GPL-3.0 DFIS repository by egoistpizza, cloned from https://github.com/egoistpizza/DFIS. Original dfis.py retained as reference. It uses a single paste-link workflow and Windows per-user registration.

## Product Principles
- Collect first, download in a batch, install deliberately.
- Existing fonts and original font bytes are protected.
- Cache management is visible and controllable.
- Keep the actual DaFont browsing experience useful in both themes.

- Manage inventories both Windows font registry hives and font folders, including missing registrations and unregistered files. Families group styles and collection faces. Previews use the fonts Windows makes available locally.
- Red favourites, yellow pins, project tags, comparison of up to four families, format/location/health filters, name/download/install sorting. Dates unknown before tracking remain unknown.
- Download History persists independently of collection and ZIP retention. Cached licence/readme text can be read from associated packs.
- Per-user font uninstall is explicit and backed up, with Restore and conflict/integrity checks. All-user, Windows and externally stored fonts use Windows Settings. Broken-font checks report missing/unreadable/structural failures separately from warnings and unsupported formats. Repair means reinstalling a verified original through Windows; the app does not rewrite font data.

- Health classification cross-checks supported fonts with Windows DirectWrite face loading and sampled glyph metrics. Unsupported legacy files and unregistered unknown files stay neutral. All fonts defaults to registered families, with extra files in the location selector. Preview coverage identifies missing sample characters without treating absent glyphs as corrupt files; browser preview failures remain separate from structural errors.

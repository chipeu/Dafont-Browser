---
name: Dafont Browser
description: A focused Windows font collection and installation app
colors:
  background: "#ffffff"
  foreground: "#171717"
  secondary: "#f5f5f5"
  border: "#e5e5e5"
  muted: "#696969"
  dark-background: "#171717"
  dark-foreground: "#f5f5f5"
  dark-secondary: "#262626"
  dark-border: "#343434"
  favourite: "#c72d42"
  dark-favourite: "#fa6577"
  pinned: "#946300"
  dark-pinned: "#facc15"
  warning: "#936100"
  dark-warning: "#edc15f"
typography:
  body:
    fontFamily: "Segoe UI, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  metadata:
    fontSize: "10px"
  caption:
    fontSize: "11px"
  label:
    fontSize: "12px"
  font-name:
    fontSize: "14px"
  identity:
    fontSize: "15px"
  compact-heading:
    fontSize: "16px"
  catalogue-heading:
    fontSize: "18px"
  heading:
    fontFamily: "Segoe UI, sans-serif"
    fontSize: "23px"
    fontWeight: 600
    letterSpacing: "-0.025em"
rounded:
  small: "4px"
  control: "6px"
  dialog: "12px"
spacing:
  base: "4px"
  inset: "20px"
components:
  button-primary:
    backgroundColor: "{colors.foreground}"
    textColor: "{colors.background}"
    rounded: "{rounded.control}"
    height: "36px"
---

# Dafont Browser design

The user explicitly chose shadcn/ui components and styling. This commitment governs the app shell; app screens are implemented directly in code.

## Tokens
- Typeface: Segoe UI, the Windows interface face. 13px body; 15px app identity and collection heading; 23px Downloads heading.
- Light: white canvas, neutral-950 foreground, neutral-100 secondary surfaces, neutral-200 dividers.
- Dark: neutral-900 canvas, neutral-100 foreground, neutral-800 secondary surfaces, neutral-700 dividers.
- Buttons: 6px corners, 36px default height; compact controls 32px.
- Spacing: 4px base, 20px side panel inset, 24–34px page spacing.
- Borders define regions. Dialog alone carries elevation.

## Desktop surface
Operate mode. Familiar shadcn shell: 64px top navigation, 180px category sidebar, custom search and preview controls, font specimen rows, and persistent 320px collection pane. At smaller desktop widths the sidebars become 155px and 290px. Window minimum is 900 × 600. The actual website is an on-demand fallback; its webview is closed when returning to the catalogue.

## Interaction
The signature interaction is typing one sample and comparing it across genuine DaFont previews, then adding fonts to the collection without downloading yet. Preview text is debounced 350ms. Size changes scale the existing source immediately without network requests. Lazy previews use four request slots and bounded caches. Collection selection and explicit Download / Install remain unchanged.

Settings use the shadcn Radix dialog with focus management and Escape support. The native website webview is hidden while the dialog is open, so it cannot cover or steal clicks from the modal.

## DaFont appearance
The catalogue inherits the app's Light, Dark or System theme. Preview images retain original glyph shapes and use multiply/screen blending against the actual canvas. The original-site fallback retains its host-limited injected theme.

Mouse-wheel inertia uses a requestAnimationFrame loop only while moving, with time-based exponential damping. Small precision deltas use native scrolling. Keyboard and pointer input cancel pending movement. Reduced motion disables inertia and transitions. Page changes use one 180ms arrival motion; the default remains visible.

## States
Empty collection uses the T+ icon and “Added fonts appear here.” Keep helper copy brief and use “collection” consistently. Downloads and installs use per-pack status and actionable errors. Disabled actions stay visible. Existing fonts are kept. Removing a collection item preserves its cached ZIP until expiration or manual clearing.

Progress uses the shadcn Radix progress primitive: byte totals for downloads, processed font files for installation, and a batch summary in the collection footer. Unknown download sizes use a moving activity bar rather than an invented percentage. Completed batch status stays visible. Settings includes a shadcn Switch for the built-in request blocker; toggling it reloads DaFont.

Explanations about previews, validation, retention and blocking live in the collapsible Settings Help section. Listing errors name recovery actions; empty searches offer returning to New fonts.

Manage extends the existing specimen-row layout. Active hearts use red and active pins use yellow/gold, as requested. Paired aria-pressed states make colour supplemental. Local Windows font previews load only for visible rows, unload when the surface is inactive, and show an explicit unavailable state rather than substituting another font. Family details contain paths, project tags, dates and management actions. Confirmation is reserved for uninstall/restore. History lives under Downloads and remains independent of the ZIP cache.

Preview recovery keeps the specimen row in place. Original preview and Previous preview are short muted captions; unavailable images offer Retry and View on DaFont. The UI never substitutes another font as if it were the requested specimen.

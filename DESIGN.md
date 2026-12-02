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
typography:
  body:
    fontFamily: "Segoe UI, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  heading:
    fontFamily: "Segoe UI, sans-serif"
    fontSize: "23px"
    fontWeight: 600
    letterSpacing: "-0.025em"
rounded:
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
Operate mode. Familiar shadcn shell: 64px top navigation, DaFont browser controls, actual website as the main surface, persistent 320px collection pane. At smaller desktop widths the collection becomes 290px. Window minimum is 900 × 600.

## Interaction
The signature interaction is a font moving from the actual DaFont website into the collection without downloading yet. The collection exposes selection, download progress, validated pack readiness, and a separate installation action. Individual actions are reachable beside each pack. Downloads view provides a compact, selectable table.

Settings use the shadcn Radix dialog with focus management and Escape support. The native website webview is hidden while the dialog is open, so it cannot cover or steal clicks from the modal.

## DaFont appearance
An injected, host-limited stylesheet changes site surfaces and text. Only font-preview elements are inverted; the whole page is never inverted. Original preview shapes and site content remain intact. Theme follows Light, Dark or System settings, including system appearance changes.

## States
Empty collection uses the T+ icon and “Added fonts appear here.” Keep helper copy brief and use “collection” consistently. Downloads and installs use per-pack status and actionable errors. Disabled actions stay visible. Existing fonts are kept. Removing a collection item preserves its cached ZIP until expiration or manual clearing.

Progress uses the shadcn Radix progress primitive: byte totals for downloads, processed font files for installation, and a batch summary in the collection footer. Unknown download sizes use a moving activity bar rather than an invented percentage. Completed batch status stays visible. Settings includes a shadcn Switch for the built-in request blocker; toggling it reloads DaFont.

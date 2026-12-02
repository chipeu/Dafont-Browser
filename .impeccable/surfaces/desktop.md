# Desktop app

Mode: Operate. Code-led implementation. The user explicitly chose shadcn/ui styling and components, Rust, the actual DaFont site, and a persistent selection tray. These pinned choices govern the surface.

THESIS: Collect font families on the real DaFont site, download them together, then install deliberately.
OWN-WORLD: Familiar shadcn controls with restrained neutral surfaces, Windows interface typography, and the actual font previews as the visual focus.
STORY: Browse → add to collection → select → download → install one or many.
FIRST VIEWPORT: Compact top navigation; category sidebar; custom search, sample text and size controls; large font specimen rows; persistent collection showing selection and separate Download/Install buttons.
FORM: User-pinned shadcn desktop application, dark/light/system variants. No illustration or comp required for this operation screen.

Constraints: Windows desktop only, minimum 900 × 600. Catalogue is the default; one webview until the original-site fallback opens. Settings hides that child view and returning closes it. Fonts are supplied by DaFont, not fabricated. Preview size changes are local and preview loads are bounded. Settings Help holds detailed explanations. Progress comes from real bytes or processed files. Motion respects reduced-motion preferences.

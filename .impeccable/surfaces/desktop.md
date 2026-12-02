# Desktop app

Mode: Operate. Code-led implementation. The user explicitly chose shadcn/ui styling and components, Rust, the actual DaFont site, and a persistent selection tray. These pinned choices govern the surface.

THESIS: Collect font families on the real DaFont site, download them together, then install deliberately.
OWN-WORLD: Familiar shadcn controls with restrained neutral surfaces, Windows interface typography, and the actual font previews as the visual focus.
STORY: Browse → add to collection → select → download → install one or many.
FIRST VIEWPORT: Compact top navigation; browser history and search; actual DaFont webview; persistent collection showing selection and separate Download/Install buttons.
FORM: User-pinned shadcn desktop application, dark/light/system variants. No illustration or comp required for this operation screen.

Constraints: Windows desktop only, minimum 900 × 600. Website controls remain reachable next to the cart. Settings hides the child webview to preserve modal focus and click behavior. Progress comes from real bytes or processed files, never elapsed-time estimates. Request blocking is local and small.

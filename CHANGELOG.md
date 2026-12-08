# Changelog

## 0.3.0

A redesigned settings studio, persistent collapsible sections, expanded crosshair customization, and cleaner defaults.

### Redesigned Studio & Preview
- **Split Workbench layout:** Replaced the narrow side preview with a full-width top preview stage featuring inline renaming, quick source switching (`Designer` / `CS code` / `Image`), and a 1-click Share Code copy button.
- **Upgraded preview controls:** Added `1× / 2× / 4× / 8×` zoom and `Dark / Mid / Light / Grid` backdrops with center axis guides.
- **Layers rail & tabbed inspector:** Always-visible layers rail with 1-click shape buttons, layer duplication, reordering, and visibility toggles, paired with a compact tabbed inspector (`Shape`, `Style & Outline`, `Placement & Shadow`).
- **Persistent collapsible dropdowns:** Collapse or expand `My crosshairs`, `Presets`, and every editor/inspector section. Open/closed states, zoom, backdrop, and linked-length preferences persist silently in `config.toml` under `[ui]` without triggering overlay reloads.

### New Crosshair Customization
- **New shapes:** Added **Chevron** (configurable length, thickness, opening angle, and gap) and **Diamond** (hollow or filled).
- **Per-layer transforms:** Added free **Rotation (`0°–355°`)** with quick angle presets and per-layer **Offset X / Y**.
- **Crisp pixels toggle:** Per-layer option to disable anti-aliasing for hard, solid pixel edges.
- **Faster editing:** Added a **Linked H/V length** toggle for lines, **Duplicate layer**, and 6 quick FPS color swatches.
- **Share codes v2:** Backwards-compatible `NEXORY-` v2 encoding for the new shapes, rotation, offsets, and crisp mode while keeping existing v1 designs identical.

### Behavior & Quality of Life
- **Hide while in Settings:** Automatically hides the screen overlay while the Settings window is focused (configurable under **General → Overlay**).
- **Opt-in global shortcuts:** Global shortcuts are now off by default with no pre-bound keys. Enable them under **Settings → Shortcuts** and bind only the actions you want.

## 0.1.0 (unreleased)

First public release.

- Click-through crosshair overlay: per-pixel alpha, centred on the game's own centre pixel, about
  1.5 MB of memory and no CPU while idle.
- Crosshair designer: lines, dots, rings and brackets in layers, each with its own colour,
  opacity and outline, with a live preview at 1×, 2× and 4×.
- `NEXORY-` share codes: the code contains the whole design, so sharing needs no server and a
  code can never be changed; the same design always gives the same code.
- Import `NEXORY-` codes and CS2 / CS:GO share codes (all current formats); CS codes can be
  opened in the designer as identical layers.
- Built-in presets alongside your own crosshairs; customize a preset to edit a copy.
- PNG, WebP, SVG and animated GIF crosshairs, with scale, opacity, offset and drop shadow.
- Auto-show: the crosshair appears while a game is focused, recognised with Discord's public game
  list or per-app rules.
- Tray menu, global hotkeys (toggle, switch crosshair, 1 px nudges) and a settings window that
  runs as a separate process.
- Optional Windows installer (per-user by default, optional startup shortcut and clean uninstaller)
  alongside the standalone portable executable.

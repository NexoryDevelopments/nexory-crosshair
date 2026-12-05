# Changelog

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

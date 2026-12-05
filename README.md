<p align="center">
  <img src="assets/brand/icon.svg" width="88" alt="Nexory Crosshair">
</p>

# Nexory Crosshair

A lightweight, injection-free crosshair overlay for Windows.

## What's included

- **Crosshair designer** — Stack lines, dots, rings, and brackets with per-layer color, opacity, and outline, previewed live on screen.
- **Shareable codes** — Every designed crosshair encodes into a self-contained `NEXORY-` code (no server or account needed). Also imports CS2 and CS:GO share codes (`CS…`, `CSGO-…`), PNG, WebP, SVG, and animated GIFs, plus built-in presets.
- **Auto-show** — Optionally shows the crosshair only while a game is focused using Discord's public detectable-games list and per-app overrides.
- **Global hotkeys** — Toggle visibility, cycle crosshairs, and nudge position by 1 px without leaving your game.
- **Lightweight** — ~1.5 MB RAM and 0% CPU while idle. Runs from the system tray with optional **Start with Windows** and **Start minimized**.

## Getting started

1. Download **`NexoryCrosshairSetup.exe`** (installer) or **`Nexory Crosshair.exe`** (portable) from [Releases](https://github.com/NexoryDevelopments/nexory-crosshair/releases).
2. Run it — the overlay starts in the system tray. Left-click the tray icon to open Settings, or right-click for quick actions.
3. Run your game in **windowed** or **borderless fullscreen** mode (exclusive fullscreen draws over all desktop overlays).

Settings are stored in `%APPDATA%\NexoryCrosshair\config.toml`. For portable mode, place a `config.toml` next to `Nexory Crosshair.exe`.

### Default hotkeys

| Action | Shortcut |
|---|---|
| Show / hide crosshair | `Alt+Shift+X` |
| Next / previous crosshair | `Alt+Shift+N` / `Alt+Shift+B` |
| Nudge 1 px (hold to repeat) | `Alt+Shift+Arrow keys` |
| Reset offset | `Alt+Shift+R` |
| Open settings | `Alt+Shift+S` |

All shortcuts can be changed or disabled in **Settings → Shortcuts**.

## How it works

One executable handles three roles:

- **Overlay (default)** — Renders the crosshair once into a cropped premultiplied BGRA bitmap and hands it to Windows via `UpdateLayeredWindow` on a click-through, always-on-top layered window (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`). No render loop runs while idle.
- **Settings (`--settings`)** — Launches the GPUI settings window in a separate process. Closing it returns all UI/GPU memory to the OS.
- **Game catalog refresh (`--refresh-games`)** — When auto-show and automatic game recognition are enabled, downloads Discord's public game executable list at most once per day and saves a local TSV lookup file. No personal data is sent.

No DLL injection, no graphics/input hooks, and no game memory reading. Focus tracking uses an out-of-context WinEvent notification and `PROCESS_QUERY_LIMITED_INFORMATION` (the same minimal access Task Manager uses to read an executable path), and hotkeys use Win32 `RegisterHotKey`.

## Building from source

Requires Windows and stable Rust (edition 2024):

```sh
cargo build --release                       # full app with settings UI
cargo build --release --no-default-features # overlay only (~2 MB; edits config.toml in default editor)
cargo test
```

To build the Windows installer locally (requires [Inno Setup 6](https://jrsoftware.org/isinfo.php)):

```sh
iscc installer\nexory-crosshair.iss
```

## Disclaimer

- **Built with AI:** This project was built with heavy AI assistance. I prefer to be open and upfront about that — feel free to read the code, audit it, open issues, or contribute improvements.
- **Anti-cheat / competitive play:** Nexory Crosshair does not inject into games, hook graphics APIs, or read game memory, but some leagues or games disallow external crosshair overlays by policy. Check the rules before using it in competitive play.

## License

Licensed under [GPL-3.0-or-later](LICENSE).

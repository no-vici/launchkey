<p align="center">
  <img src="assets/launchkey.svg" width="96" alt="launchkey logo">
</p>

# launchkey

A minimal, sub-10ms TUI Floating Popup application launcher for Linux (Wayland/Sway/Hyprland) and macOS, built with `ratatui`, `crossterm`, and `nucleo-matcher`.

## Features
- **XDG Desktop Entry Scanner**: Scans standard + Flatpak application directories, filters `NoDisplay`/`Hidden`, strips `%u/%U/%f/%F` Exec codes, and supports `Terminal=true`.
- **Fuzzy Search + Frecency**: Powered by `nucleo-matcher` combined with usage frequency & recency (`~/.local/share/launchkey/frecency.json`).
- **Prefix Modes**:
  - `= <expr>`: Quick calculator (`Enter` copies result to clipboard).
  - `! <cmd>`: Run a detached background shell command.
- **Dmenu Mode (`--dmenu`)**: Pipe any list via `stdin` and output the selected line to `stdout`.
- **Clean Process Detachment**: Uses `setsid()` + `Stdio::null()` so launched apps survive after the popup closes.
- **Permanent Command Overrides**: Press `Ctrl+e` on any app to open the multi-line command editor (`Left`/`Right`, `Home`/`Ctrl+a`, `End`/`Ctrl+e`, `Backspace`/`Delete`) and save custom commands permanently to `~/.config/launchkey/overrides.json` (only user-edited commands are stored; newly installed apps are discovered automatically).

## Installation (Manjaro / Arch)
```bash
./scripts/arch-install.sh
```

To uninstall:
```bash
./scripts/arch-uninstall.sh
```

Or build manually with Cargo:
```bash
cargo build --release
```

## Sway Floating Popup Configuration
Add to `~/.config/sway/config`:
```sway
for_window [app_id="launchkey"] {
    floating enable
    sticky enable
    border pixel 2
    resize set 600 340
    move position center
}

bindsym $mod+space exec foot --app-id=launchkey -W 60x16 launchkey
```

## Keybindings
| Key | Action |
| --- | --- |
| Type | Real-time fuzzy filter |
| `Ctrl+j` / `Ctrl+n` / `Down` | Next item |
| `Ctrl+k` / `Ctrl+p` / `Up` | Previous item |
| `Enter` | Launch app / evaluate / run command / print dmenu selection |
| `Shift+Enter` | Launch app inside `$TERMINAL -e` |
| `Ctrl+e` | Edit launch command & save permanently (`~/.config/launchkey/overrides.json`) |
| `Ctrl+u` | Clear search query |
| `Esc` / `Ctrl+c` | Quit |

## Manual
See [launchkey-manual.tex](file:///home/codegpt/antigravity/launchkey/docs/launchkey-manual/launchkey-manual.tex) (ConTeXt source, matching `dirkey-manual`).

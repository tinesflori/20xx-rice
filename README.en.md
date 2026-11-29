# 20XX rice

[Русская версия](README.md) · **English**

![screenshot](docs/screenshot.png)

A dark-red, pixel-flavoured desktop for Arch/EndeavourOS on Openbox + LXDE:
dynamic colours derived from your wallpaper, pixel icons, polybar, rofi, dunst,
zsh with autosuggestions, and a SoundCloud TUI player.

## What it does

- **Dynamic theming** — `ember-theme` extracts a palette from the wallpaper and
  recolours GTK, Openbox, polybar, kitty, rofi, dunst, icons and desktop labels.
- **Wallpaper watcher** — `ember-watch` notices wallpaper changes in pcmanfm and
  re-themes everything automatically.
- **Wallpaper gallery** — `Super+W`, thumbnails in rofi, one click to apply.
- **Pixel icons** — folders, drives and trash are regenerated as 8-bit SVG and
  tinted with the current palette.
- **polybar** — workspaces, clickable window list, cava equalizer, CPU/RAM,
  battery (if present), volume, network, update counter, clock.
- **Window animations** — soft open/close and workspace transitions
  (requires the picom animations fork, flag `--with-animations`).
- **Cassette effect** — VHS overlay with scanlines, grain and a tracking band,
  plus insert/eject sounds. `Super+Shift+V`.
- **zsh** — history autosuggestions, syntax highlighting, git-aware prompt,
  plus `eza`/`bat`/`zoxide`/`fzf` instead of bare `ls`/`cat`.
- **Window tiling** — `ember-tile` lays windows out master + stack with gaps,
  like a tiling WM. `Super+Return` opens a terminal directly in the layout.
- **Volume/brightness OSD** — themed dunst progress bar when you change them.
- **Clipboard history** — `Super+V`: rofi list, selection copies it back.
- **Now playing in polybar** — current MUSIC track; click pauses, right-click skips.
- **Day/night wallpapers** — `ember-daynight` and a timer: light theme by day.
- **Nerd Font icons** — glyphs in the panel and `eza --icons` in the terminal.
- **Power menu** — `Super+Esc`: lock, logout, reboot, shutdown.
- **Lock screen** — `Super+L`, i3lock-color tinted to the current wallpaper palette.
- **Screen recording** — `Super+Shift+R` (toggle), files in `~/Videos`.
- **dunst** — themed notifications.
- **tmux** — themed status bar.
- **MUSIC** — a terminal SoundCloud player written in Rust (ratatui + mpv):
  Russian and English search, queue, playlists, likes, cava equalizer. When
  launched from xterm or without a terminal it reopens itself in kitty. Album art
  is shown on the right: kitty graphics in kitty, truecolor half-blocks in other
  terminals and on Windows (cache in `~/.cache/ember/covers`).

## Requirements

- Arch Linux or EndeavourOS
- Openbox + LXDE (configs target `lxde-rc.xml`; lxpanel is not used)
- GTK theme needs `Arc-Dark` (`arc-gtk-theme-eos` on EndeavourOS,
  `arc-gtk-theme` from AUR)
- Icons need `Qogir-Dark` (`eos-qogir-icons` on EndeavourOS)

## Fonts

Only **two** fonts are required, both open source (SIL OFL 1.1) and downloaded
automatically by the installer:

| Font | License | Used for |
|---|---|---|
| DotGothic16 | OFL-1.1 | UI, terminal, panel, window titles |
| JetBrains Mono | OFL-1.1 | terminal fallback |
| Symbols Nerd Font | MIT / CC BY 4.0 | panel icons and `eza` |

Manual install (offline):

```bash
mkdir -p ~/.local/share/fonts/pixel
# put DotGothic16-Regular.ttf and JetBrainsMono-*.ttf there
fc-cache -f ~/.local/share/fonts
```

Nothing proprietary is bundled — see [THIRD_PARTY.md](THIRD_PARTY.md).

## Install

```bash
git clone https://github.com/tinesflori/20xx-rice ~/20xx-rice
cd ~/20xx-rice
./install.sh
```

Options:

| Flag | Effect |
|---|---|
| `--with-zapret` | enable the HTTP→SOCKS bridge for zapret (127.0.0.1:987) |
| `--set-shell` | make zsh the login shell |
| `--with-animations` | build picom with window animations (pijulius branch) |
| `--skip-packages` | do not touch pacman |
| `--build-player` | build the player from source instead of downloading the binary |

### Prebuilt player binary

If you don't want to compile Rust, grab the static binary from
[Releases](https://github.com/tinesflori/20xx-rice/releases/latest). It is built
against musl, has no glibc dependency and runs on any x86_64 distribution:

```bash
mkdir -p ~/.local/bin
curl -L -o ~/.local/bin/ember-music \
  https://github.com/tinesflori/20xx-rice/releases/latest/download/ember-music-linux-x86_64
chmod +x ~/.local/bin/ember-music
```

You still need `mpv` for playback (`sudo pacman -S mpv` or your distro package).
Album art uses the kitty graphics protocol.

### AUR

`packaging/aur/20xx-rice` contains a PKGBUILD and `.SRCINFO`. Once published on AUR:

```bash
yay -S 20xx-rice
20xx-rice-install   # write configs to ~ and apply the theme
```

The package installs the theme into `/usr/share/20xx-rice` and puts the installer
shortcut in `/usr/bin`; configs are written to your home directory when you run it.

### Windows

The player also builds for Windows — grab the `.exe` from
[Releases](https://github.com/tinesflori/20xx-rice/releases/latest):

```powershell
# 1. download ember-music-windows-x86_64.exe
# 2. install mpv (required for sound): scoop install mpv  (or winget / mpv.io)
# 3. run it in Windows Terminal:
.\ember-music-windows-x86_64.exe kira
```

- queue and playlists: `%APPDATA%\ember`
- cache: `%LOCALAPPDATA%\ember`
- album art is drawn with truecolor half-blocks (same as any non-kitty terminal);
  everything works: search, queue, playlists, likes, seeking, progress-bar clicks;
- the player switches the Windows console to UTF-8, so Cyrillic is not garbled
  (in legacy conhost set the font to Consolas; Windows Terminal is best).

### Desktops and other resolutions

The theme is not laptop-only:

- no battery — the `BAT` module simply disappears from the panel;
- the network module follows the default route, so Ethernet and Wi-Fi both work
  (no hardcoded `wlan0`);
- wallpaper and screen recording adapt to the current resolution;
- brightness: sysfs backlight first, otherwise `xrandr` on the active output;
  if neither exists, the hotkey does nothing quietly;
- the panel starts on the primary monitor (or the first connected one).

Log out and back in when finished.

## Checkup

After installation (and after tweaking configs) run:

```bash
ember-check
```

It changes nothing, just prints `✓` / `!` / `✗` for:

- syntax of every installed script (bash and python);
- required commands (polybar, picom, mpv, cava, ffmpeg, xrandr…);
- X session, resolution, whether polybar is running and Openbox responds;
- panel modules: battery (or its absence) and IP address;
- Openbox XML configs, wallpaper and palette;
- the player (native binary or Python) and mpv;
- cassette frames and the wallpaper generator;
- leftover laptop assumptions (`wlan0`, `BAT0`, `LVDS`) and foreign absolute paths.

Manual equivalents:

```bash
bash -n ~/.local/bin/ember-*          # bash scripts
head -c2 ~/.local/bin/ember-* | grep -q '#!'  # skip python/ELF
~/.local/bin/ember-battery            # empty on desktops
~/.local/bin/ember-net                # IP or offline
command -v shellcheck && shellcheck ~/.local/bin/ember-panel
```

## Window tiling

`Super+Return` opens kitty and tiles immediately: the first window takes the
full-height left column, the rest stack on the right with 6 px gaps. Like a
tiling WM, windows never overlap.

- `Super+T` — re-tile manually;
- `Super+Shift+T` — tile terminals only;
- fullscreen windows (video, games) are left alone;
- opening a terminal does nothing until there are at least two windows;
- gap size: `EMBER_GAP=10 ember-tile`.

Panel, window frames and multiple monitors are taken into account (windows tile
on their own monitor).

## Keybindings

| Keys | Action |
|---|---|
| `Super+Return` | terminal (tiled automatically) |
| `Super+E` | rofi launcher |
| `Super+W` | wallpaper gallery |
| `Print` / `Super+Shift+S` | region screenshot |
| `Super+Shift+W` | re-theme from current wallpaper |
| `Super+T` | tile windows |
| `Super+Shift+T` | tile terminals only |
| `Super+Shift+V` | cassette effect on/off |
| `Super+Shift+R` | screen recording on/off |
| `Super+L` | lock screen |
| `Super+Esc` | power menu |
| `Super+V` | clipboard history |
| `XF86Audio*` | pause / next / previous track |
| `Super+Space` | Openbox menu |
| `Super+Q` / `Super+F` | close / maximize |

## SoundCloud player

```bash
ember-music          # TUI
ember-music кино     # search immediately
```

Controls: `/` search, `Enter` play, `Tab` switch **results/queue**,
`a` add to queue, `A` add all results, `d` remove from queue,
`u` load a SoundCloud user's likes, `s` save playlist, `l` load playlist,
`space` pause, `n`/`p` next/prev, `←`/`→` seek (or click the progress bar),
`+`/`-` volume, `r` reconnect, `q` quit.

The queue persists between runs (`~/.config/ember/queue.json`),
playlists live in `~/.config/ember/playlists.json`.

The player talks to the SoundCloud API directly and refreshes its `client_id`
on its own. If your ISP blocks the media CDN, use a VPN or run the installer
with `--with-zapret`.

## Wallpapers

No third-party artwork is included. The installer generates a procedural
wallpaper; drop your own images into `~/.wallpapers/` and pick them with
`Super+W` — the palette follows automatically.

## Uninstall

Backups go to `~/.config-backup-<date>`. `./uninstall.sh` restores the latest
backup and removes installed files.

## License

MIT for the code and configs — see [LICENSE](LICENSE).
Fonts are OFL-1.1; system themes (Arc, Qogir) are GPL-3.0 and are not
redistributed.

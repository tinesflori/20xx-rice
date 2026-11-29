# Third-party components

## Bundled in this repository — MIT

- all scripts in `scripts/`, `assets/`, `extras/`
- configuration files in `config/`
- generated sound effects in `sounds/`

See [LICENSE](LICENSE).

## Downloaded automatically by `install.sh` — SIL Open Font License 1.1

These are **not** stored in the repository, the installer fetches them:

| Font | Use | License |
|---|---|---|
| [DotGothic16](https://github.com/google/fonts/tree/main/ofl/dotgothic16) | UI, terminal, window titles, panel | OFL-1.1 |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) | terminal fallback | OFL-1.1 |
| [Symbols Nerd Font](https://github.com/ryanoasis/nerd-fonts) | panel/terminal icons | MIT (glyphs also CC BY 4.0) |

Both licenses allow free use, modification and redistribution.

## Used from the system — GPL-3.0, not redistributed

| Component | Use |
|---|---|
| Arc GTK theme (`arc-gtk-theme`, `arc-gtk-theme-eos`) | base for the recolored GTK theme |
| Qogir icon theme (`eos-qogir-icons`) | base for the pixel icons |

The installer only reads them from `/usr/share` and writes recolored copies
into your home directory. Nothing GPL is copied into this repository.

## Rust crates used by the player — MIT / Apache-2.0

The player in `src/music/` links the following crates (not stored in the repo,
fetched by `cargo`):

| Crate | License |
|---|---|
| ratatui | MIT |
| crossterm | MIT |
| serde, serde_json | MIT / Apache-2.0 |
| ureq | MIT / Apache-2.0 |
| regex | MIT / Apache-2.0 |
| libc | MIT / Apache-2.0 |
| base64 | MIT / Apache-2.0 |
| fs2 | MIT / Apache-2.0 |

## Not included

Artwork from *Milk inside a bag of milk inside a bag of milk* is copyrighted
by its authors and is **not** part of this project. The default wallpaper is
generated procedurally; add your own images to `~/.wallpapers/`.

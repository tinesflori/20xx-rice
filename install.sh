#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────
#  20XX rice — установщик темы, панели, терминала и плеера
#  Arch / EndeavourOS + Openbox/LXDE
# ─────────────────────────────────────────────────────────────
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
H="$HOME"
TS="$(date +%Y%m%d-%H%M%S)"
BACKUP="$H/.config-backup-$TS"

WITH_ZAPRET=0
SKIP_PACKAGES=0
SET_SHELL=0
WITH_ANIM=0
PLAYER_BUILD=0
for a in "$@"; do
    case "$a" in
        --with-zapret)   WITH_ZAPRET=1 ;;
        --skip-packages) SKIP_PACKAGES=1 ;;
        --build-player) PLAYER_BUILD=1 ;;
        --set-shell)     SET_SHELL=1 ;;
        --with-animations) WITH_ANIM=1 ;;
        -h|--help)
            echo "usage: ./install.sh [--with-zapret] [--set-shell] [--skip-packages] [--with-animations] [--build-player]"
            exit 0 ;;
    esac
done

say()  { printf '\n\033[38;5;167m▓ %s\033[0m\n' "$*"; }
ok()   { printf '  \033[38;5;114m✓\033[0m %s\n' "$*"; }
warn() { printf '  \033[38;5;214m!\033[0m %s\n' "$*"; }

[ -f /etc/arch-release ] || { echo "Нужен Arch/EndeavourOS"; exit 1; }
command -v pacman >/dev/null || { echo "Нет pacman"; exit 1; }

# ───────── пакеты ─────────
if [ "$SKIP_PACKAGES" -eq 0 ]; then
    say "Установка пакетов"
    sudo pacman -S --needed --noconfirm \
        picom polybar rofi dunst maim slop xclip tmux \
        zsh zsh-autosuggestions zsh-syntax-highlighting \
        kitty gcc python-pillow python-gobject imagemagick mpv fastfetch \
        bat eza zoxide fzf cava unzip xorg-xinput xorg-xdpyinfo xorg-xwininfo wmctrl || warn "часть пакетов не установилась"
    sudo pacman -S --needed --noconfirm arc-gtk-theme-eos eos-qogir-icons 2>/dev/null \
        || warn "Arc/Qogir недоступны — тема GTK/иконки могут не собраться"
    if ! command -v i3lock >/dev/null 2>&1; then
        if command -v yay >/dev/null 2>&1; then
            yay -S --needed --noconfirm i3lock-color >/dev/null 2>&1 \
                || sudo pacman -S --needed --noconfirm i3lock >/dev/null 2>&1
        else
            sudo pacman -S --needed --noconfirm i3lock >/dev/null 2>&1
        fi
    fi
    ok "пакеты готовы"
fi

# ───────── бэкап ─────────
say "Бэкап конфигов в $BACKUP"
mkdir -p "$BACKUP"
for p in .zshrc .bashrc .gtkrc-2.0 .config/kitty .config/polybar .config/rofi \
         .config/picom .config/dunst .config/openbox .config/lxsession \
         .config/gtk-3.0 .config/gtk-4.0 .config/fastfetch .tmux.conf \
         .themes/20XX .themes/20XX-GTK .local/bin .local/share/ember; do
    src="$H/$p"
    [ -e "$src" ] || continue
    dst="$BACKUP/$(echo "$p" | tr '/' '_')"
    cp -a "$src" "$dst" 2>/dev/null || true
done
ok "бэкап сделан"

# ───────── копирование конфигов ─────────
say "Конфиги"
put() {
    local src="$1" dst="$2"
    mkdir -p "$(dirname "$dst")"
    sed "s|@HOME@|$H|g" "$src" > "$dst"
}
put "$REPO/config/shell/zshrc"            "$H/.zshrc"
put "$REPO/config/shell/bashrc"           "$H/.bashrc"
put "$REPO/config/gtk/gtkrc-2.0"          "$H/.gtkrc-2.0"
put "$REPO/config/kitty/kitty.conf"       "$H/.config/kitty/kitty.conf"
put "$REPO/config/kitty/ember-colors.conf" "$H/.config/kitty/ember-colors.conf"
put "$REPO/config/polybar/config.ini"     "$H/.config/polybar/config.ini"
put "$REPO/config/polybar/colors.ini"     "$H/.config/polybar/colors.ini"
put "$REPO/config/rofi/config.rasi"       "$H/.config/rofi/config.rasi"
put "$REPO/config/rofi/ember.rasi"        "$H/.config/rofi/ember.rasi"
put "$REPO/config/picom/picom.conf"       "$H/.config/picom/picom.conf"
put "$REPO/config/dunst/dunstrc"          "$H/.config/dunst/dunstrc"
put "$REPO/config/openbox/lxde-rc.xml"    "$H/.config/openbox/lxde-rc.xml"
put "$REPO/config/openbox/menu.xml"       "$H/.config/openbox/menu.xml"
put "$REPO/config/lxsession/desktop.conf" "$H/.config/lxsession/LXDE/desktop.conf"
put "$REPO/config/lxsession/autostart"    "$H/.config/lxsession/LXDE/autostart"
put "$REPO/config/gtk/gtk-3.0/gtk.css"    "$H/.config/gtk-3.0/gtk.css"
put "$REPO/config/gtk/gtk-4.0/gtk.css"    "$H/.config/gtk-4.0/gtk.css"
put "$REPO/config/fastfetch/config.jsonc" "$H/.config/fastfetch/config.jsonc"
put "$REPO/config/tmux/.tmux.conf"         "$H/.tmux.conf"
ok "конфиги установлены"

# ───────── скрипты ─────────
say "Скрипты"
mkdir -p "$H/.local/bin" "$H/.local/share/ember"
for s in ember-theme ember-watch ember-taskbar ember-wallpaper \
         ember-shot ember-panel ember-brightness ember-http-bridge \
         ember-cassette ember-cassette.py ember-cava \
         ember-power ember-lock ember-record ember-updates ember-update-run \
         ember-battery ember-net ember-check ember-tile ember-term \
         ember-osd ember-volume ember-clip ember-nowplaying ember-media \
         ember-daynight; do
    install -Dm755 "$REPO/scripts/$s" "$H/.local/bin/$s"
done
install -Dm644 "$REPO/scripts/xwin.py"        "$H/.local/share/ember/xwin.py"
install -Dm644 "$REPO/assets/make-wallpaper.py" "$H/.local/share/ember/make-wallpaper.py"
install -Dm644 "$REPO/scripts/build-icons.py" "$H/.local/share/ember/build-icons.py"
install -Dm644 "$REPO/scripts/set-desktop.py" "$H/.local/share/ember/set-desktop.py"
install -Dm644 "$REPO/scripts/build-gtk-theme.py" "$H/.local/share/ember/build-gtk-theme.py"
mkdir -p "$H/.local/share/ember/sounds"
python3 "$REPO/assets/cassette/make_frames.py" >/dev/null 2>&1 || warn "кадры кассеты не сгенерировались"
python3 "$REPO/assets/cassette/make-cassette-sounds.py" >/dev/null 2>&1 || warn "звуки кассеты не сгенерировались"
ok "скрипты установлены"

# ───────── плеер MUSIC (Rust, Python как запасной) ─────────
say "Плеер MUSIC"
install -Dm755 "$REPO/scripts/ember-music.py" "$H/.local/bin/ember-music.py"
PLAYER_OK=0
PLAYER_URL="https://github.com/tinesflori/20xx-rice/releases/latest/download/ember-music-linux-x86_64"

# 1) готовый статический бинарник (не нужен Rust и glibc)
if [ "$PLAYER_BUILD" -eq 0 ] && [ "$(uname -m)" = "x86_64" ] && command -v curl >/dev/null 2>&1; then
    TMPBIN=$(mktemp)
    chmod +x "$TMPBIN" 2>/dev/null || true
    if curl -fsSL --retry 2 --max-time 90 -o "$TMPBIN" "$PLAYER_URL" 2>/dev/null \
        && head -c 4 "$TMPBIN" | grep -q ELF \
        && timeout 10 "$TMPBIN" --version >/dev/null 2>&1; then
        install -Dm755 "$TMPBIN" "$H/.local/bin/ember-music"
        PLAYER_OK=1
        ok "плеер: готовый статический бинарник"
    else
        warn "готовый бинарник не скачался — пробую собрать из исходников"
    fi
    rm -f "$TMPBIN"
fi

# 2) локальная сборка
if [ "$PLAYER_OK" -eq 0 ]; then
    export PATH="$H/.cargo/bin:$PATH"
    CARGO="$(command -v cargo 2>/dev/null || true)"
    if [ -n "$CARGO" ] && ( cd "$REPO/src/music" && "$CARGO" build --release ) >/dev/null 2>&1; then
        install -Dm755 "$REPO/src/music/target/release/ember-music" "$H/.local/bin/ember-music"
        PLAYER_OK=1
        ok "плеер собран из Rust"
    fi
fi

# 3) запасной вариант
if [ "$PLAYER_OK" -eq 0 ]; then
    warn "нет бинарника и cargo — ставлю Python-версию (медленнее)"
    install -Dm755 "$REPO/scripts/ember-music.py" "$H/.local/bin/ember-music"
fi

# ───────── шрифты ─────────
say "Шрифты"
FDIR="$H/.local/share/fonts/pixel"
mkdir -p "$FDIR"
DG_OK=0
for u in \
    "https://github.com/google/fonts/raw/main/ofl/dotgothic16/DotGothic16-Regular.ttf" \
    "https://raw.githubusercontent.com/google/fonts/main/ofl/dotgothic16/DotGothic16-Regular.ttf" \
    "https://cdn.jsdelivr.net/gh/google/fonts@main/ofl/dotgothic16/DotGothic16-Regular.ttf"; do
    curl -sL --retry 2 --max-time 60 -o "$FDIR/DotGothic16-Regular.ttf" "$u" 2>/dev/null || true
    if [ -s "$FDIR/DotGothic16-Regular.ttf" ] && \
        [ "$(stat -c%s "$FDIR/DotGothic16-Regular.ttf" 2>/dev/null || echo 0)" -gt 100000 ]; then
        DG_OK=1
        break
    fi
done
[ "$DG_OK" -eq 1 ] || warn "DotGothic16 не скачался — останется системный шрифт"
if [ ! -f "$FDIR/JetBrainsMono-Regular.ttf" ]; then
    TMP=$(mktemp -d)
    if curl -sL --max-time 90 -o "$TMP/jbm.zip" \
        https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip; then
        unzip -qo "$TMP/jbm.zip" -d "$TMP/jbm" 2>/dev/null || true
        cp "$TMP"/jbm/fonts/ttf/*.ttf "$FDIR/" 2>/dev/null || warn "JetBrains Mono не распаковался"
    fi
    rm -rf "$TMP"
fi
SYM="$H/.local/share/fonts/nerd"
if ! fc-list 2>/dev/null | grep -qi "Symbols Nerd Font"; then
    mkdir -p "$SYM"
    TMP=$(mktemp -d)
    if curl -sL --max-time 90 -o "$TMP/nerd.zip" \
        https://github.com/ryanoasis/nerd-fonts/releases/latest/download/NerdFontsSymbolsOnly.zip; then
        unzip -qo "$TMP/nerd.zip" 'SymbolsNerdFont*.ttf' -d "$SYM" 2>/dev/null \
            || warn "символы Nerd Font не распаковались"
    else
        warn "Nerd Font (символы) не скачался — иконки будут пустыми"
    fi
    rm -rf "$TMP"
fi
fc-cache -f "$H/.local/share/fonts" >/dev/null 2>&1 || true
ok "шрифты готовы"

# ───────── тема GTK и иконки ─────────
say "Тема GTK"
if [ -d /usr/share/themes/Arc-Dark ]; then
    python3 "$H/.local/share/ember/build-gtk-theme.py" || warn "GTK-тема не собралась"
else
    warn "нет Arc-Dark — установи arc-gtk-theme (AUR) или arc-gtk-theme-eos"
fi

if [ -d /usr/share/icons/Qogir-Dark ]; then
    python3 "$H/.local/share/ember/build-icons.py" || warn "иконки не собрались"
else
    warn "нет Qogir-Dark — иконки останутся системными"
fi

# ───────── анимации (опционально) ─────────
if [ "$WITH_ANIM" -eq 1 ]; then
    say "Сборка picom с анимациями (AUR-ветка)"
    sudo pacman -S --needed --noconfirm base-devel meson ninja git \
        libconfig libdbus libepoxy libev pcre2 pixman \
        xcb-util-image xcb-util-renderutil libglvnd >/dev/null 2>&1 || true
    TMPA=$(mktemp -d)
    if git clone -q -b implement-window-animations --depth 1 \
        https://github.com/pijulius/picom.git "$TMPA/picom"; then
        ( cd "$TMPA/picom" && meson setup build --buildtype=release >/dev/null 2>&1 \
            && ninja -C build >/dev/null 2>&1 \
            && sudo ninja -C build install >/dev/null 2>&1 ) \
            && ok "picom с анимациями собран" || warn "сборка picom не удалась"
    else
        warn "не удалось клонировать picom"
    fi
    rm -rf "$TMPA"
else
    if ! picom --version 2>/dev/null | grep -q 'dbd5343\|e7b14\|anim'; then
        sed -i '/^animations = /d; /^animation-/d' "$H/.config/picom/picom.conf"
        warn "анимации окон требуют форк picom (--with-animations)"
    fi
fi

# ───────── тема Openbox ─────────
mkdir -p "$H/.themes/20XX/openbox-3"
cp -n "$REPO"/assets/openbox/*.xbm "$H/.themes/20XX/openbox-3/" 2>/dev/null || true

# ───────── обои и применение ─────────
say "Обои и тема"
python3 "$REPO/assets/make-wallpaper.py" || warn "обои не сгенерировались"
EMBER_WALL_LIGHT=1 python3 "$REPO/assets/make-wallpaper.py" >/dev/null 2>&1 \
    || warn "светлые обои не сгенерировались"
"$H/.local/bin/ember-theme" "$H/.wallpapers/ember.png" || warn "тема не применилась"

# ───────── systemd ─────────
say "Службы"
mkdir -p "$H/.config/systemd/user"
for u in ember-http-bridge ember-daynight; do
    install -Dm644 "$REPO/systemd/$u.service" "$H/.config/systemd/user/$u.service"
    [ -f "$REPO/systemd/$u.timer" ] && \
        install -Dm644 "$REPO/systemd/$u.timer" "$H/.config/systemd/user/$u.timer"
done
systemctl --user daemon-reload 2>/dev/null || true
if [ "$WITH_ZAPRET" -eq 1 ]; then
    systemctl --user enable --now ember-http-bridge.service 2>/dev/null \
        && ok "HTTP-мост через zapret включён" \
        || warn "мост не включился"
fi
systemctl --user enable --now ember-daynight.timer 2>/dev/null || true

# ───────── ярлык плеера ─────────
mkdir -p "$H/.local/share/applications" "$H/.local/share/icons"
install -Dm644 "$REPO/assets/icons/ember-music.svg" "$H/.local/share/icons/ember-music.svg"
sed "s|@HOME@|$H|g" "$REPO/assets/ember-music.desktop" > "$H/.local/share/applications/ember-music.desktop"
chmod +x "$H/.local/share/applications/ember-music.desktop"
DESK="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$H/Desktop")"
[ -d "$DESK" ] && cp "$H/.local/share/applications/ember-music.desktop" "$DESK/MUSIC.desktop"

# ───────── оболочка ─────────
if [ "$SET_SHELL" -eq 1 ]; then
    if ! grep -q '^/usr/bin/zsh$' /etc/shells 2>/dev/null; then
        echo /usr/bin/zsh | sudo tee -a /etc/shells >/dev/null
    fi
    sudo chsh -s /usr/bin/zsh "$(id -un)" || warn "chsh не сработал"
fi

say "Готово"
cat <<EOF
  Перезайди в сессию LXDE, чтобы всё применилось.
  Полезное:
    ember-theme <картинка>   — перекрасить систему под обои
    ember-wallpaper          — галерея обоев (Super+W)
    ember-music              — плеер SoundCloud
    ember-shot               — скриншот области (Print)
  Бэкап старых конфигов: $BACKUP
EOF
[ "$SET_SHELL" -eq 0 ] && echo "  Сделать zsh основной оболочкой:  chsh -s /usr/bin/zsh"

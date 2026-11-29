#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────
#  Системное оформление: экран входа LXDM + тема GRUB
#  ВНИМАНИЕ: трогает /etc/lxdm и загрузчик. Делает бэкапы.
#  Запускать после install.sh:  ./extras/system-theme.sh [картинка]
# ─────────────────────────────────────────────────────────────
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
H="$HOME"
IMG="${1:-$H/.wallpapers/ember.png}"
[ -f "$IMG" ] || { echo "нет картинки: $IMG"; exit 1; }
command -v magick >/dev/null || { echo "нужен imagemagick"; exit 1; }

echo "▓ Готовлю фон для входа"
TMP=$(mktemp -d)
magick "$IMG" -resize 1920x1080^ -gravity center -extent 1920x1080 \
    -modulate 60,90,100 -fill '#0b0607' -colorize 35 "$TMP/login.png"
sudo install -Dm644 "$TMP/login.png" /usr/share/endeavouros/backgrounds/20xx-login.png

if [ -d "$H/.themes/20XX-GTK" ]; then
    echo "▓ Копирую GTK-тему для greeter"
    sudo rm -rf /usr/share/themes/20XX-GTK
    sudo cp -r "$H/.themes/20XX-GTK" /usr/share/themes/20XX-GTK
fi

echo "▓ Настраиваю LXDM"
sudo cp -n /etc/lxdm/lxdm.conf /etc/lxdm/lxdm.conf.bak-20xx 2>/dev/null || true
sudo sed -i 's|^bg=.*|bg=/usr/share/endeavouros/backgrounds/20xx-login.png|; s|^gtk_theme=.*|gtk_theme=20XX-GTK|' /etc/lxdm/lxdm.conf

echo "▓ Тема GRUB"
command -v grub-mkfont >/dev/null || { echo "нет grub-mkfont"; exit 1; }
mkdir -p "$TMP/theme"
magick "$IMG" -resize 1920x1080^ -gravity center -extent 1920x1080 \
    -modulate 45,85,100 -fill '#0b0607' -colorize 48 "$TMP/theme/background.png"
grub-mkfont -s 24 -o "$TMP/theme/dot24.pf2" "$H/.local/share/fonts/pixel/DotGothic16-Regular.ttf"
grub-mkfont -s 16 -o "$TMP/theme/dot16.pf2" "$H/.local/share/fonts/pixel/DotGothic16-Regular.ttf"
cp "$REPO/extras/grub-theme.txt" "$TMP/theme/theme.txt"

sudo cp -n /boot/grub/grub.cfg /boot/grub/grub.cfg.bak-20xx 2>/dev/null || true
sudo cp -n /etc/default/grub /etc/default/grub.bak-20xx 2>/dev/null || true
sudo mkdir -p /boot/grub/themes/20xx
sudo cp "$TMP"/theme/* /boot/grub/themes/20xx/
if sudo grep -q '^GRUB_THEME=' /etc/default/grub; then
    sudo sed -i 's|^GRUB_THEME=.*|GRUB_THEME="/boot/grub/themes/20xx/theme.txt"|' /etc/default/grub
else
    echo 'GRUB_THEME="/boot/grub/themes/20xx/theme.txt"' | sudo tee -a /etc/default/grub >/dev/null
fi
sudo grub-mkconfig -o /boot/grub/grub.cfg >/dev/null 2>&1
sudo grub-script-check /boot/grub/grub.cfg && echo "  grub.cfg проверен"

rm -rf "$TMP"
echo "Готово. Тема входа и GRUB применятся после перезагрузки."

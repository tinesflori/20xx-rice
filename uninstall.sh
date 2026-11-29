#!/usr/bin/env bash
# Возврат последнего бэкапа и удаление установленных файлов
set -euo pipefail
H="$HOME"
LAST=$(ls -d "$H"/.config-backup-* 2>/dev/null | sort | tail -1 || true)

echo "Удаляю установленные файлы..."
rm -rf "$H/.themes/20XX" "$H/.themes/20XX-GTK" "$H/.icons/Qogir-Dark"
rm -f "$H/.local/bin"/ember-{theme,watch,music,music.py,taskbar,wallpaper,shot,panel,brightness,http-bridge,keyclick,foldersound,power,lock,record,updates,update-run,battery,net,check,tile,term,osd,volume,clip,nowplaying,media,daynight,cassette,cassette.py,cava}
rm -rf "$H/.local/share/ember"
rm -f "$H/.config/systemd/user"/ember-*.service "$H/.config/systemd/user"/ember-*.timer
systemctl --user daemon-reload 2>/dev/null || true

if [ -n "$LAST" ] && compgen -G "$LAST/*" >/dev/null; then
    echo "Восстанавливаю из $LAST"
    for f in "$LAST"/*; do
        name=$(basename "$f")
        target="$H/$(echo "$name" | sed 's|_|/|g')"
        mkdir -p "$(dirname "$target")"
        cp -a "$f" "$target"
    done
    echo "Готово. Перезайди в сессию."
elif [ -n "$LAST" ]; then
    echo "Бэкап пуст — восстанавливать нечего."
else
    echo "Бэкапов нет."
fi

# AUR

Готовый пакет темы: `20xx-rice`.

## Сборка локально

```bash
cd packaging/aur/20xx-rice
makepkg -f          # соберёт 20xx-rice-<ver>-1-any.pkg.tar.zst
sudo pacman -U 20xx-rice-*.pkg.tar.zst
20xx-rice-install   # разложит конфиги в ~ и применит тему
```

## Публикация в AUR

1. Зарегистрируйся на https://aur.archlinux.org и добавь свой SSH-ключ.
2. Создай пакет через веб-интерфейс (имя `20xx-rice`).
3. Залей файлы:

```bash
git clone ssh://aur@aur.archlinux.org/20xx-rice.git
cp packaging/aur/20xx-rice/PKGBUILD packaging/aur/20xx-rice/.SRCINFO 20xx-rice/
cd 20xx-rice && git add PKGBUILD .SRCINFO && git commit -m "20xx-rice 1.2.0" && git push
```

При обновлении версии:

```bash
# поправь pkgver и sha256sums в PKGBUILD
makepkg --printsrcinfo > .SRCINFO
git commit -am "upgpkg: 20xx-rice <ver>" && git push
```

Пакет ставит тему в `/usr/share/20xx-rice`, а установщик — в `/usr/bin/20xx-rice-install`.
Конфиги и обои пишутся в домашний каталог при запуске установщика.

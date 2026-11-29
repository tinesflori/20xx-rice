#!/usr/bin/env python3
"""
Собирает ~/.themes/20XX-GTK из системной Arc-Dark:
- распаковывает CSS и ассеты из gresource
- подменяет gtk.css на импорт ember.css (его перекрашивает ember-theme)
- готовит базовый CSS для ~/.config/ember
"""
import os
import shutil
import sys

try:
    from gi.repository import Gio
except ImportError:
    sys.exit("нужен пакет python-gobject")

HOME = os.path.expanduser("~")
SRC = "/usr/share/themes/Arc-Dark"
DST = f"{HOME}/.themes/20XX-GTK"
CFG = f"{HOME}/.config/ember"
RES_PREFIX = "/org/gnome/arc-theme"


def extract_assets(res, prefix, out_dir):
    n = 0
    try:
        children = list(res.enumerate_children(prefix, Gio.ResourceLookupFlags.NONE))
    except Exception:
        return 0
    for child in children:
        path = child if child.startswith("/") else prefix.rstrip("/") + "/" + child
        if child.endswith("/"):
            n += extract_assets(res, path, out_dir)
            continue
        rel = path[len(RES_PREFIX + "/"):]
        target = os.path.join(out_dir, rel)
        os.makedirs(os.path.dirname(target), exist_ok=True)
        data = res.lookup_data(path, Gio.ResourceLookupFlags.NONE)
        with open(target, "wb") as f:
            f.write(data.get_data())
        n += 1
    return n


def main():
    if not os.path.isdir(SRC):
        sys.exit("нет /usr/share/themes/Arc-Dark — установи arc-gtk-theme")

    os.makedirs(os.path.dirname(DST), exist_ok=True)
    shutil.copytree(SRC, DST, dirs_exist_ok=True)
    os.makedirs(CFG, exist_ok=True)

    for base, bname in (("gtk-3.0", "base-gtk3.css"), ("gtk-4.0", "base-gtk4.css")):
        res_path = f"{SRC}/{base}/gtk.gresource"
        if not os.path.exists(res_path):
            continue
        res = Gio.Resource.load(res_path)
        extract_assets(res, f"{RES_PREFIX}/assets", f"{DST}/{base}")

        css = res.lookup_data(f"{RES_PREFIX}/gtk-main-dark.css",
                              Gio.ResourceLookupFlags.NONE)
        with open(f"{CFG}/{bname}", "wb") as f:
            f.write(css.get_data())

        for fn in ("gtk.css", "gtk-dark.css"):
            with open(f"{DST}/{base}/{fn}", "w") as f:
                f.write('@import url("ember.css");\n')

    idx = f"{DST}/index.theme"
    if os.path.exists(idx):
        s = open(idx).read().replace("Name=Arc-Dark", "Name=20XX-GTK")
        open(idx, "w").write(s)

    print("тема GTK собрана:", DST)


if __name__ == "__main__":
    main()

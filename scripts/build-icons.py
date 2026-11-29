#!/usr/bin/env python3
"""
Собирает пользовательскую тему иконок Qogir-Dark: переопределяются только
places/ и apps/, всё остальное — симлинки на системную тёмную тему.
"""
import os
import re
import shutil

SYS = "/usr/share/icons/Qogir-Dark"
DST = os.path.expanduser("~/.icons/Qogir-Dark")
OVERRIDE = {"places", "apps"}
SIZE_RE = re.compile(r"^\d+(@2x)?$")


def link(src, dst):
    if not os.path.lexists(dst):
        os.symlink(src, dst)


def main():
    if os.path.islink(DST):
        os.unlink(DST)
    elif os.path.isdir(DST):
        shutil.rmtree(DST)
    os.makedirs(DST)

    for entry in sorted(os.listdir(SYS)):
        if entry in ("index.theme", "icon-theme.cache"):
            continue
        src = os.path.join(SYS, entry)
        dst = os.path.join(DST, entry)
        if os.path.isdir(src) and (SIZE_RE.match(entry) or entry == "scalable"):
            os.makedirs(dst)
            for sub in sorted(os.listdir(src)):
                ssrc = os.path.join(src, sub)
                sdst = os.path.join(dst, sub)
                if sub in OVERRIDE:
                    os.makedirs(sdst, exist_ok=True)
                else:
                    link(ssrc, sdst)
        else:
            link(src, dst)

    # index.theme берём системный (в нём есть список Directories), меняем только описание
    with open(os.path.join(SYS, "index.theme"), encoding="utf-8") as f:
        idx = f.read()
    idx = idx.replace("Name=Qogir-Dark", "Name=Qogir-Dark", 1)
    idx = idx.replace("Comment=Flat and colorful personality icon theme",
                      "Comment=Qogir-Dark with Ember recolored folders")
    with open(os.path.join(DST, "index.theme"), "w", encoding="utf-8") as f:
        f.write(idx)
    print("иконки: тема-оверрайд собрана")


if __name__ == "__main__":
    main()

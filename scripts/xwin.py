#!/usr/bin/env python3
"""xwin — минимальный доступ к окнам X11 через ctypes (без внешних процессов)."""
import ctypes as C


class X:
    def __init__(self):
        self.lib = C.cdll.LoadLibrary("libX11.so.6")
        self.lib.XOpenDisplay.restype = C.c_void_p
        self.lib.XOpenDisplay.argtypes = [C.c_char_p]
        self.dpy = self.lib.XOpenDisplay(None)
        if not self.dpy:
            raise RuntimeError("нет дисплея")
        self.lib.XDefaultRootWindow.restype = C.c_ulong
        self.lib.XDefaultRootWindow.argtypes = [C.c_void_p]
        self.root = self.lib.XDefaultRootWindow(C.c_void_p(self.dpy))
        self.lib.XInternAtom.restype = C.c_ulong
        self.lib.XInternAtom.argtypes = [C.c_void_p, C.c_char_p, C.c_int]
        self.lib.XGetWindowProperty.restype = C.c_int
        self.lib.XGetWindowProperty.argtypes = [
            C.c_void_p, C.c_ulong, C.c_ulong, C.c_long, C.c_long, C.c_int,
            C.c_ulong, C.POINTER(C.c_ulong), C.POINTER(C.c_int),
            C.POINTER(C.c_ulong), C.POINTER(C.c_ulong),
            C.POINTER(C.POINTER(C.c_ubyte))]
        self.lib.XFree.argtypes = [C.c_void_p]
        self.lib.XFlush.argtypes = [C.c_void_p]
        self._atoms = {}

    def atom(self, name):
        if name not in self._atoms:
            self._atoms[name] = self.lib.XInternAtom(
                C.c_void_p(self.dpy), name.encode(), False)
        return self._atoms[name]

    def prop(self, win, name):
        at = self.atom(name)
        atype = C.c_ulong()
        afmt = C.c_int()
        n = C.c_ulong()
        after = C.c_ulong()
        data = C.POINTER(C.c_ubyte)()
        rc = self.lib.XGetWindowProperty(
            C.c_void_p(self.dpy), win, at, 0, 2048, False, 0,
            C.byref(atype), C.byref(afmt), C.byref(n), C.byref(after),
            C.byref(data))
        if rc != 0 or not data or atype.value == 0:
            if data:
                self.lib.XFree(data)
            return None
        try:
            if afmt.value == 8:
                return bytes(bytearray(data[:n.value]))
            if afmt.value == 32:
                arr = C.cast(data, C.POINTER(C.c_ulong))
                return [arr[i] for i in range(n.value)]
        finally:
            self.lib.XFree(data)
        return None

    def text(self, win, name):
        v = self.prop(win, name)
        if isinstance(v, bytes):
            return v.split(b"\0", 1)[0].decode("utf-8", "replace")
        return ""

    def clients(self):
        return self.prop(self.root, "_NET_CLIENT_LIST") or []

    def current_desktop(self):
        v = self.prop(self.root, "_NET_CURRENT_DESKTOP")
        return int(v[0]) if v else 0

    def active(self):
        v = self.prop(self.root, "_NET_ACTIVE_WINDOW")
        return int(v[0]) if v else 0

    def title(self, win):
        t = self.text(win, "_NET_WM_NAME")
        return t or self.text(win, "WM_NAME")

    def wm_class(self, win):
        v = self.prop(win, "WM_CLASS")
        if isinstance(v, bytes):
            parts = [p.decode("utf-8", "replace") for p in v.split(b"\0") if p]
            return parts[-1] if parts else ""
        return ""

    def desktop_of(self, win):
        v = self.prop(win, "_NET_WM_DESKTOP")
        return int(v[0]) if v else -1


def snapshot(x):
    """Список окон: (id, title, class, desktop)."""
    out = []
    for w in x.clients():
        t = x.title(w)
        if not t:
            continue
        out.append((w, t, x.wm_class(w), x.desktop_of(w)))
    return out

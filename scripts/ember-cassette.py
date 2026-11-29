#!/usr/bin/env python3
"""ember-cassette.py — VHS-оверлей поверх экрана (сканлайны, зерно, трекинг)."""
import os

import cairo
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, GLib, Gtk  # noqa: E402

BASE = os.path.expanduser("~/.local/share/ember/cassette")
FRAMES = [os.path.join(BASE, f"frame{i}.png") for i in range(4)]
FPS_MS = 140


class Overlay(Gtk.Window):
    def __init__(self):
        super().__init__()
        self.set_decorated(False)
        self.set_skip_taskbar_hint(True)
        self.set_skip_pager_hint(True)
        self.set_accept_focus(False)
        self.set_focus_on_map(False)
        self.set_keep_above(True)
        self.set_type_hint(Gdk.WindowTypeHint.NOTIFICATION)
        self.set_app_paintable(True)
        screen = self.get_screen()
        vis = screen.get_rgba_visual()
        if vis:
            self.set_visual(vis)
        # подстраиваемся под текущий экран, а не под 1366x768
        self.W = max(320, screen.get_width())
        self.H = max(240, screen.get_height())
        self.set_default_size(self.W, self.H)
        self.move(0, 0)
        self.frames = [
            GdkPixbuf.Pixbuf.new_from_file(f).scale_simple(
                self.W, self.H, GdkPixbuf.InterpType.BILINEAR)
            for f in FRAMES
        ]
        self.i = 0
        self.connect("draw", self.on_draw)
        self.connect("realize", self.on_realize)
        GLib.timeout_add(FPS_MS, self.tick)

    def on_realize(self, widget):
        try:
            region = cairo.Region(cairo.RectangleInt(0, 0, 0, 0))
            widget.get_window().input_shape_combine_region(region, 0, 0)
        except Exception:
            pass

    def on_draw(self, widget, cr):
        cr.set_operator(cairo.OPERATOR_SOURCE)
        Gdk.cairo_set_source_pixbuf(cr, self.frames[self.i], 0, 0)
        cr.paint()
        return False

    def tick(self):
        self.i = (self.i + 1) % len(self.frames)
        self.queue_draw()
        return True


def main():
    win = Overlay()
    win.connect("destroy", Gtk.main_quit)
    win.show_all()
    Gtk.main()


if __name__ == "__main__":
    main()

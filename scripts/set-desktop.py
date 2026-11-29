#!/usr/bin/env python3
"""Переключение рабочего стола Openbox через _NET_CURRENT_DESKTOP."""
import ctypes, sys

class Data(ctypes.Union):
    _fields_ = [("b", ctypes.c_char * 20),
                ("s", ctypes.c_short * 10),
                ("l", ctypes.c_long * 5)]

class XClientMessageEvent(ctypes.Structure):
    _fields_ = [("type", ctypes.c_int),
                ("serial", ctypes.c_ulong),
                ("send_event", ctypes.c_int),
                ("display", ctypes.c_void_p),
                ("window", ctypes.c_ulong),
                ("message_type", ctypes.c_ulong),
                ("format", ctypes.c_int),
                ("data", Data)]

class XEvent(ctypes.Union):
    _fields_ = [("xclient", XClientMessageEvent),
                ("pad", ctypes.c_long * 24)]

x11 = ctypes.cdll.LoadLibrary("libX11.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XInternAtom.restype = ctypes.c_ulong
x11.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x11.XSendEvent.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int,
                           ctypes.c_long, ctypes.POINTER(XEvent)]
x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]

dpy = x11.XOpenDisplay(None)
root = x11.XDefaultRootWindow(dpy)
atom = x11.XInternAtom(dpy, b"_NET_CURRENT_DESKTOP", False)

ev = XEvent()
ev.xclient.type = 33
ev.xclient.send_event = 1
ev.xclient.display = dpy
ev.xclient.window = root
ev.xclient.message_type = atom
ev.xclient.format = 32
ev.xclient.data.l[0] = int(sys.argv[1])
ev.xclient.data.l[1] = 0
x11.XSendEvent(dpy, root, False, (1 << 20) | (1 << 19), ctypes.byref(ev))
x11.XSync(dpy, False)
print("desktop ->", sys.argv[1])

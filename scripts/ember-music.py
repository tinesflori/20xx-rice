#!/usr/bin/env python3
"""
ember-music — TUI-плеер SoundCloud в стиле Ember.
Поиск, очередь, пауза, перемотка, громкость. Бэкенд — mpv (HLS).
"""
import curses
import json
import locale
import os
import re
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

locale.setlocale(locale.LC_ALL, "")

API = "https://api-v2.soundcloud.com"
CFG = os.path.expanduser("~/.config/ember/soundcloud.json")
# сокет свой у каждого процесса: два плеера не мешают друг другу
SOCK = f"/tmp/ember-mpv-{os.getuid()}-{os.getpid()}.sock"
PROXY = "http://127.0.0.1:9888"
DEFAULT_CID = "zQBXL76oebJv6L1OhUMMtNEmdG6Th0wF"

ACCENT = 167
ACCENT2 = 174
DIM = 244


# ─────────────────────── SoundCloud API ───────────────────────
def load_cid():
    try:
        return json.load(open(CFG)).get("client_id") or DEFAULT_CID
    except Exception:
        return DEFAULT_CID


def save_cid(cid):
    os.makedirs(os.path.dirname(CFG), exist_ok=True)
    json.dump({"client_id": cid, "ts": int(time.time())}, open(CFG, "w"))


CID = load_cid()


def api_get(url, timeout=20):
    with urllib.request.urlopen(url, timeout=timeout) as r:
        return json.load(r)


def api(path, **params):
    params["client_id"] = CID
    url = f"{API}{path}?{urllib.parse.urlencode(params)}"
    try:
        return api_get(url)
    except urllib.error.HTTPError as e:
        if e.code == 401 and refresh_cid():
            params["client_id"] = CID
            return api_get(f"{API}{path}?{urllib.parse.urlencode(params)}")
        raise


def search_tracks(q, limit=20):
    d = api("/search/tracks", q=q, limit=limit, linked_partitioning=1)
    out = []
    for t in d.get("collection", []):
        out.append({
            "id": t.get("id"),
            "title": t.get("title", "?"),
            "user": (t.get("user") or {}).get("username", ""),
            "ms": t.get("duration") or 0,
            "raw": t,
        })
    return out


class StreamBlocked(Exception):
    pass


def stream_url(track):
    raw = track["raw"]
    trs = (raw.get("media") or {}).get("transcodings") or []
    trs.sort(key=lambda x: 0 if x["format"]["protocol"] == "progressive" else 1)
    blocked = False
    for tr in trs:
        try:
            u = tr["url"] + f"?client_id={CID}"
            d = api_get(u)
            if d.get("url"):
                return d["url"]
        except urllib.error.HTTPError as e:
            if e.code in (403, 404):
                blocked = True
            continue
        except Exception:
            continue
    if blocked:
        raise StreamBlocked("403")
    return None


def refresh_cid():
    """Запасной путь: достать client_id через r.jina.ai (если старый протух)."""
    global CID
    try:
        req = urllib.request.Request(
            "https://r.jina.ai/https://soundcloud.com/",
            headers={"X-Return-Format": "html"})
        html = urllib.request.urlopen(req, timeout=40).read().decode("utf-8", "ignore")
        urls = sorted(set(re.findall(r"https://a-v2\.sndcdn\.com/assets/[^\"' ]+\.js", html)))
        for u in urls:
            try:
                js = urllib.request.urlopen(u, timeout=20).read().decode("utf-8", "ignore")
            except Exception:
                continue
            m = re.search(r'client_id\s*:\s*"([0-9a-zA-Z]{32})"', js)
            if m:
                CID = m.group(1)
                save_cid(CID)
                return CID
    except Exception:
        pass
    return None


# ─────────────────────── mpv ───────────────────────
def bridge_up():
    try:
        s = socket.create_connection(("127.0.0.1", 9888), timeout=0.3)
        s.close()
        return True
    except Exception:
        return False


USE_PROXY = bridge_up()
if USE_PROXY:
    for _k in ("http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY"):
        os.environ[_k] = PROXY


class Mpv:
    def __init__(self):
        self.proc = None
        self.sock = None
        self.buf = b""
        self.rid = 0
        self.start()

    def start(self):
        try:
            os.unlink(SOCK)
        except OSError:
            pass
        args = ["mpv", "--no-video", "--idle=yes", "--really-quiet",
                "--no-terminal", f"--input-ipc-server={SOCK}"]
        if USE_PROXY:
            args.append(f"--http-proxy={PROXY}")
        self.proc = subprocess.Popen(
            args,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(50):
            if os.path.exists(SOCK):
                return
            time.sleep(0.1)

    def _close(self):
        try:
            if self.sock:
                self.sock.close()
        except OSError:
            pass
        self.sock = None
        self.buf = b""

    def _connect(self):
        self._close()
        s = socket.socket(socket.AF_UNIX)
        s.settimeout(1.0)
        s.connect(SOCK)
        self.sock = s

    def cmd(self, *args, timeout=1.0):
        """Команда по постоянному соединению: без коннекта на каждый кадр."""
        for attempt in (0, 1):
            try:
                if self.sock is None:
                    self._connect()
                self.sock.settimeout(timeout)
                self.rid += 1
                rid = self.rid
                self.sock.sendall((json.dumps(
                    {"command": list(args), "request_id": rid}) + "\n").encode())
                while True:
                    while b"\n" not in self.buf:
                        chunk = self.sock.recv(65536)
                        if not chunk:
                            raise OSError("mpv закрыл соединение")
                        self.buf += chunk
                    line, self.buf = self.buf.split(b"\n", 1)
                    try:
                        msg = json.loads(line.decode())
                    except ValueError:
                        continue
                    if msg.get("request_id") == rid:
                        return msg
            except (OSError, socket.timeout):
                self._close()
                if attempt:
                    return None
        return None

    def prop(self, name):
        r = self.cmd("get_property", name)
        return r.get("data") if r else None

    def play(self, url):
        self.cmd("loadfile", url, "replace")

    def quit(self):
        self.cmd("quit", timeout=0.5)
        if self.proc:
            try:
                self.proc.terminate()
            except Exception:
                pass


# ─────────────────────── TUI ───────────────────────
def fmt(ms):
    s = int(ms / 1000)
    return f"{s // 60}:{s % 60:02d}"


QUEUE = os.path.expanduser("~/.config/ember/queue.json")
PLAYLISTS = os.path.expanduser("~/.config/ember/playlists.json")


def load_json(path, default):
    try:
        return json.load(open(path, encoding="utf-8"))
    except Exception:
        return default


def save_json(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=1)


def brief(t):
    return {"id": t.get("id"), "title": t.get("title", "?"),
            "user": t.get("user", ""), "ms": t.get("ms", 0)}


class App:
    def __init__(self, scr, start_query=""):
        self.scr = scr
        self.mpv = Mpv()
        self.results = []
        self.queue = load_json(QUEUE, [])
        self.playlists = load_json(PLAYLISTS, {})
        self.view = "queue" if (not start_query and self.queue) else "results"
        self.sel = {"results": 0, "queue": 0}
        self.off = {"results": 0, "queue": 0}
        self.query = ""
        self.prompt = None      # None | search | save | load
        self.buf = ""
        self.status = "нажми / чтобы искать"
        self.playing_track = None
        self.playing_ctx = None
        self.playing_idx = -1
        self.now = ""
        self.thread = None
        self.anchor_pos = None
        self.anchor_time = time.time()
        self.reloading = False
        self.reload_started = 0.0
        self.blocked = False
        self._pr = None
        self._pr_time = 0.0
        if start_query:
            self.query = start_query
            self.do_search(start_query)

    # --- данные ---
    def active(self):
        return self.results if self.view == "results" else self.queue

    def save_queue(self):
        save_json(QUEUE, self.queue)

    def do_search(self, q):
        def work():
            try:
                self.results = search_tracks(q)
                self.sel["results"] = 0
                self.off["results"] = 0
                self.view = "results"
                self.status = f"найдено: {len(self.results)}"
            except Exception as e:
                self.status = f"ошибка: {e}"
        self.status = "поиск…"
        self.thread = threading.Thread(target=work, daemon=True)
        self.thread.start()

    def load_likes(self, name):
        def work():
            try:
                d = api("/search/users", q=name, limit=5)
                users = d.get("collection", [])
                if not users:
                    self.status = "пользователь не найден"
                    return
                u = users[0]
                likes = api(f"/users/{u['id']}/likes", limit=50)
                out = []
                for item in likes.get("collection", []):
                    t = item.get("track")
                    if not t or not t.get("id"):
                        continue
                    out.append({"id": t["id"], "title": t.get("title", "?"),
                                "user": (t.get("user") or {}).get("username", ""),
                                "ms": t.get("duration", 0), "raw": t})
                self.results = out
                self.sel["results"] = 0
                self.off["results"] = 0
                self.view = "results"
                self.status = f"лайки {u.get('username', name)}: {len(out)}"
            except Exception as e:
                self.status = f"ошибка: {e}"
        self.status = "загружаю лайки…"
        threading.Thread(target=work, daemon=True).start()

    def add_to_queue(self, tracks, all_=False):
        if all_:
            items = [brief(t) for t in self.results]
        else:
            items = [brief(t) for t in ([tracks] if isinstance(tracks, dict) else tracks)]
        if not items:
            return
        self.queue.extend(items)
        self.save_queue()
        self.status = f"в очереди: {len(self.queue)}"

    def remove_selected(self):
        i = self.sel["queue"]
        if self.view == "queue" and 0 <= i < len(self.queue):
            self.queue.pop(i)
            self.sel["queue"] = max(0, min(i, len(self.queue) - 1))
            self.save_queue()
            self.status = f"в очереди: {len(self.queue)}"

    # --- воспроизведение ---
    def play_from(self, lst, idx):
        if not lst or idx < 0 or idx >= len(lst):
            return
        t = lst[idx]
        self.status = "получаю поток…"
        self.draw()

        def work():
            try:
                raw = t.get("raw")
                if not raw:
                    raw = api(f"/tracks/{t['id']}")
                u = stream_url({"raw": raw, "id": t.get("id"),
                                "title": t.get("title", "?"),
                                "user": t.get("user", "")})
                if not u:
                    self.status = "не удалось получить поток"
                    return
                self.blocked = False
                self.mpv.play(u)
                self.playing_track = t
                self.playing_ctx = lst
                self.playing_idx = idx
                self.anchor_pos = 0.0
                self.anchor_time = time.time()
                self.reloading = False
                self.now = f"{t.get('title', '?')} — {t.get('user', '')}"
                self.status = "играет"
            except StreamBlocked:
                self.blocked = True
                self.status = "SoundCloud отдаёт 403 — нужен VPN (r = повтор)"
            except Exception as e:
                self.status = f"ошибка: {e}"
        threading.Thread(target=work, daemon=True).start()

    def play(self, idx):
        self.play_from(self.active(), idx)

    # --- свойства mpv + сторож ---
    def poll(self):
        # не дёргаем mpv на каждое нажатие — только раз в 250 мс
        now = time.time()
        if self._pr is None or now - self._pr_time > 0.25:
            keys = ("time-pos", "duration", "pause", "volume",
                    "idle-active", "eof-reached", "paused-for-cache")
            self._pr = {k: self.mpv.prop(k) for k in keys}
            self._pr_time = now
        return self._pr

    def reload_stream(self, pos):
        if self.playing_track is None:
            return
        self.reloading = True
        self.reload_started = time.time()
        t = self.playing_track

        def work():
            try:
                raw = t.get("raw") or api(f"/tracks/{t['id']}")
                u = stream_url({"raw": raw, "id": t.get("id"),
                                "title": t.get("title", "?"),
                                "user": t.get("user", "")})
                if not u:
                    self.status = "поток не получен, повтор…"
                    self.reloading = False
                    return
                self.mpv.play(u)
                time.sleep(0.6)
                if pos and pos > 1:
                    self.mpv.cmd("seek", pos, "absolute")
                self.anchor_pos = pos
                self.anchor_time = time.time()
                self.status = "поток переподключён"
                self.reloading = False
            except StreamBlocked:
                self.blocked = True
                self.status = "SoundCloud отдаёт 403 — нужен VPN (r = повтор)"
                self.reloading = False
            except Exception as e:
                self.status = f"ошибка: {e}"
                self.reloading = False
        threading.Thread(target=work, daemon=True).start()

    def watchdog(self, pr):
        now = time.time()
        if self.playing_track is None or self.blocked:
            return
        if self.reloading:
            if now - self.reload_started > 8:
                self.reloading = False
            return
        if pr.get("idle-active") or pr.get("eof-reached"):
            ctx = self.playing_ctx or []
            nxt = self.playing_idx + 1
            if 0 <= nxt < len(ctx):
                self.play_from(ctx, nxt)
            else:
                self.playing_track = None
                self.now = ""
                self.status = "очередь закончилась"
            return
        if pr.get("pause"):
            self.anchor_pos = pr.get("time-pos")
            self.anchor_time = now
            return
        pos = pr.get("time-pos")
        if pos is None:
            if now - self.anchor_time > 12:
                self.reload_stream(self.anchor_pos or 0)
            return
        if self.anchor_pos is None or abs(pos - self.anchor_pos) > 0.4:
            self.anchor_pos = pos
            self.anchor_time = now
        elif now - self.anchor_time > 10:
            self.status = "залипло — переподключаю…"
            self.reload_stream(pos)

    # --- рисование ---
    def draw(self):
        s = self.scr
        s.erase()
        h, w = s.getmaxyx()
        try:
            s.attron(curses.color_pair(1))
            s.addstr(0, 0, " MUSIC ")
            s.attroff(curses.color_pair(1))
            label = ("РЕЗУЛЬТАТЫ" if self.view == "results"
                     else f"ОЧЕРЕДЬ {len(self.queue)}")
            s.attron(curses.color_pair(2))
            s.addstr(0, 7, " · SOUNDCLOUD " + "─" * max(0, w - 22 - len(label)))
            s.addstr(0, max(0, w - len(label) - 1), label)
            s.attroff(curses.color_pair(2))

            s.attron(curses.color_pair(4))
            if self.prompt == "search":
                s.addstr(1, 1, ("поиск: " + self.buf + "_")[:w - 2])
            else:
                s.addstr(1, 1, ("поиск: " + self.query)[:w - 2])
            s.attroff(curses.color_pair(4))

            if self.prompt in ("likes", "save", "load"):
                hint = {"likes": "ник SoundCloud: ",
                        "save": "имя плейлиста: ",
                        "load": "имя плейлиста: "}[self.prompt]
                s.attron(curses.color_pair(1))
                s.addstr(2, 1, (hint + self.buf + "_")[:w - 2])
                s.attroff(curses.color_pair(1))
            else:
                s.attron(curses.color_pair(2))
                s.addstr(2, 1, self.status[:w - 2])
                s.attroff(curses.color_pair(2))

            lst = self.active()
            top = 4
            bottom = h - 5
            rows = max(1, bottom - top)
            sel = self.sel[self.view]
            if sel < self.off[self.view]:
                self.off[self.view] = sel
            if sel >= self.off[self.view] + rows:
                self.off[self.view] = sel - rows + 1
            for i in range(rows):
                idx = self.off[self.view] + i
                if idx >= len(lst):
                    break
                t = lst[idx]
                mark = "▶" if (self.playing_track and
                               t.get("id") == self.playing_track.get("id")) else " "
                line = f" {mark}{idx + 1:2d}. {t.get('title', '?')} — {t.get('user', '')}"
                line = line[:w - 2].ljust(w - 2)
                if idx == sel:
                    s.attron(curses.color_pair(3))
                    s.addstr(top + i, 0, line)
                    s.attroff(curses.color_pair(3))
                else:
                    s.addstr(top + i, 0, line)

            pr = self.poll()
            self.watchdog(pr)
            pos = pr.get("time-pos") or 0
            dur = pr.get("duration") or 0
            paused = pr.get("pause")
            vol = pr.get("volume") or 0
            line = h - 4
            s.attron(curses.color_pair(1))
            s.addstr(line, 0, (" ▶ " if not paused else " ❚❚ ") +
                     (self.now or "ничего не играет")[:w - 4])
            s.attroff(curses.color_pair(1))
            barw = max(10, w - 26)
            frac = (pos / dur) if dur else 0
            filled = int(barw * frac)
            s.addstr(line + 1, 1, "[")
            s.attron(curses.color_pair(3))
            s.addstr(line + 1, 2, "█" * filled)
            s.attroff(curses.color_pair(3))
            s.addstr(line + 1, 2 + filled, "░" * (barw - filled))
            s.addstr(line + 1, 2 + barw,
                     f"] {fmt(pos * 1000)}/{fmt(dur * 1000)} vol {int(vol)}%")
            s.attron(curses.color_pair(2))
            s.addstr(h - 1, 0,
                     " / поиск · Tab · u лайки · Enter · a+ · d− · s/l · q "
                     [:w - 1])
            s.attroff(curses.color_pair(2))
        except curses.error:
            pass
        s.refresh()

    # --- главный цикл ---
    def run(self):
        curses.curs_set(0)
        curses.start_color()
        curses.use_default_colors()
        curses.init_pair(1, ACCENT, -1)
        curses.init_pair(2, DIM, -1)
        curses.init_pair(3, ACCENT, -1)
        curses.init_pair(4, ACCENT2, -1)
        self.scr.timeout(250)
        try:
            curses.mousemask(curses.BUTTON1_CLICKED)
        except Exception:
            pass

        while True:
            self.draw()
            try:
                ch = self.scr.get_wch()
            except curses.error:
                continue
            except KeyboardInterrupt:
                break

            if self.prompt is not None:
                if ch in ("\n", "\r", curses.KEY_ENTER):
                    mode, name = self.prompt, self.buf.strip()
                    self.prompt = None
                    self.buf = ""
                    if mode == "search" and name:
                        self.query = name
                        self.do_search(name)
                    elif mode == "likes" and name:
                        self.load_likes(name)
                    elif mode == "save" and name:
                        self.playlists[name] = [brief(t) for t in self.queue]
                        save_json(PLAYLISTS, self.playlists)
                        self.status = f"плейлист сохранён: {name} ({len(self.queue)})"
                    elif mode == "load":
                        if name in self.playlists:
                            self.queue = [dict(t) for t in self.playlists[name]]
                            self.sel["queue"] = 0
                            self.off["queue"] = 0
                            self.view = "queue"
                            self.save_queue()
                            self.status = f"загружен плейлист: {name} ({len(self.queue)})"
                        else:
                            names = ", ".join(sorted(self.playlists)) or "нет"
                            self.status = f"нет плейлиста «{name}». Есть: {names}"
                elif ch == "\x1b":
                    self.prompt = None
                    self.buf = ""
                elif ch in ("\x7f", "\x08", curses.KEY_BACKSPACE):
                    self.buf = self.buf[:-1]
                elif isinstance(ch, str) and ch.isprintable():
                    self.buf += ch
                continue

            if ch == curses.KEY_MOUSE:
                try:
                    _id, mx, my, _z, bstate = curses.getmouse()
                except curses.error:
                    continue
                h, w = self.scr.getmaxyx()
                if my == h - 3 and (bstate & curses.BUTTON1_CLICKED):
                    barw = max(10, w - 26)
                    frac = max(0.0, min(1.0, (mx - 2) / barw))
                    dur = self.mpv.prop("duration") or 0
                    if dur:
                        self.mpv.cmd("seek", frac * dur, "absolute")
                continue

            if ch in ("q", "\x1b"):
                break
            elif ch == "/":
                self.query = ""
                self.prompt = "search"
                self.buf = ""
            elif ch == "\t":
                self.view = "queue" if self.view == "results" else "results"
                self.status = ("очередь" if self.view == "queue" else "результаты")
            elif ch in (curses.KEY_UP, "k"):
                v = self.view
                self.sel[v] = max(0, self.sel[v] - 1)
            elif ch in (curses.KEY_DOWN, "j"):
                v = self.view
                n = len(self.active())
                self.sel[v] = min(n - 1, self.sel[v] + 1) if n else 0
            elif ch in ("\n", "\r", curses.KEY_ENTER):
                self.play(self.sel[self.view])
            elif ch == " ":
                self.mpv.cmd("cycle", "pause")
            elif ch == "a":
                if self.view == "results":
                    t = self.results[self.sel["results"]]
                    self.add_to_queue(t)
                else:
                    self.status = "уже в очереди"
            elif ch == "A":
                self.add_to_queue(None, all_=True)
            elif ch == "d":
                self.remove_selected()
            elif ch == "u":
                self.prompt = "likes"
                self.buf = ""
            elif ch == "s":
                self.prompt = "save"
                self.buf = ""
            elif ch == "l":
                self.prompt = "load"
                self.buf = ""
            elif ch == "n":
                self.play(self.sel[self.view] + 1)
            elif ch == "p":
                self.play(self.sel[self.view] - 1)
            elif ch == curses.KEY_RIGHT:
                self.mpv.cmd("seek", 5, "relative")
            elif ch == curses.KEY_LEFT:
                self.mpv.cmd("seek", -5, "relative")
            elif ch in ("+", "="):
                self.mpv.cmd("add", "volume", 5)
            elif ch == "-":
                self.mpv.cmd("add", "volume", -5)
            elif ch == "r":
                self.blocked = False
                self.status = "переподключаю…"
                self.reload_stream(self.anchor_pos or 0)
        self.mpv.quit()


def main():
    import fcntl
    lockpath = os.path.expanduser("~/.cache/ember-music.lock")
    os.makedirs(os.path.dirname(lockpath), exist_ok=True)
    lock = open(lockpath, "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        print("MUSIC уже запущен в другом окне")
        return
    q = sys.argv[1] if len(sys.argv) > 1 else ""
    try:
        curses.wrapper(lambda s: App(s, q).run())
    except KeyboardInterrupt:
        pass
    finally:
        lock.close()


if __name__ == "__main__":
    main()

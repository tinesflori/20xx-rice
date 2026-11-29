// ember-music — TUI-плеер SoundCloud в стиле 20XX rice.
// Rust: ratatui + mpv IPC. Поиск, очередь, плейлисты, лайки, перемотка.

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const API: &str = "https://api-v2.soundcloud.com";
const DEFAULT_CID: &str = "zQBXL76oebJv6L1OhUMMtNEmdG6Th0wF";
const ACCENT: Color = Color::Indexed(167);
const ACCENT2: Color = Color::Indexed(174);
const DIM: Color = Color::Indexed(244);

// ─────────────────────── модель ───────────────────────

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Track {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    ms: i64,
    #[serde(skip)]
    raw: Option<Value>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Results,
    Queue,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Prompt {
    Search,
    Likes,
    Save,
    Load,
}

struct State {
    results: Vec<Track>,
    queue: Vec<Track>,
    playlists: BTreeMap<String, Vec<Track>>,
    view: View,
    sel: [usize; 2],
    off: [usize; 2],
    query: String,
    prompt: Option<Prompt>,
    buf: String,
    status: String,
    now: String,
    cover: Option<PathBuf>,
    cover_px: Option<(u32, u32, Vec<[u8; 3]>)>,
    eq: Vec<u8>,
    playing: Option<Track>,
    playing_ctx: Vec<Track>,
    playing_idx: i64,
    anchor_pos: f64,
    anchor_time: f64,
    reloading: bool,
    reload_started: f64,
    blocked: bool,
    has_playing: bool,
}

struct CoverUi {
    image_id: i64,
    placement: Option<(u16, u16, u16, u16)>,
}

struct App {
    st: Mutex<State>,
    mpv: Mutex<Mpv>,
    proxy: Option<String>,
    kitty: bool,
    cava: Mutex<Option<Child>>,
    art: Mutex<Option<Rect>>,
    cover_ui: Mutex<CoverUi>,
}

type Term = Terminal<CrosstermBackend<io::Stdout>>;

impl App {
    fn status(&self, s: impl Into<String>) {
        self.st.lock().unwrap().status = s.into();
    }
}

// ─────────────────────── пути и json ───────────────────────

#[cfg(unix)]
fn home() -> PathBuf {
    PathBuf::from(env::var("HOME").unwrap_or_else(|_| ".".into()))
}

#[cfg(windows)]
fn home() -> PathBuf {
    PathBuf::from(env::var("USERPROFILE").unwrap_or_else(|_| ".".into()))
}

#[cfg(unix)]
fn config_dir() -> PathBuf {
    home().join(".config/ember")
}

#[cfg(windows)]
fn config_dir() -> PathBuf {
    env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home())
        .join("ember")
}

#[cfg(unix)]
fn cache_dir() -> PathBuf {
    home().join(".cache/ember")
}

#[cfg(windows)]
fn cache_dir() -> PathBuf {
    env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home())
        .join("ember")
}

fn cfg(name: &str) -> PathBuf {
    config_dir().join(name)
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn load_json<T: for<'de> Deserialize<'de>>(path: &Path, default: T) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(default)
}

fn save_json<T: Serialize>(path: &Path, value: &T) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(s) = serde_json::to_string_pretty(value) {
        let tmp = path.with_extension("tmp");
        if fs::write(&tmp, s).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
}

fn brief(t: &Track) -> Track {
    Track {
        id: t.id,
        title: t.title.clone(),
        user: t.user.clone(),
        ms: t.ms,
        raw: None,
    }
}

fn save_queue(st: &State) {
    save_json(&cfg("queue.json"), &st.queue);
}

fn save_playlists(st: &State) {
    save_json(&cfg("playlists.json"), &st.playlists);
}

// ─────────────────────── HTTP ───────────────────────

struct ApiErr {
    code: u16,
    msg: String,
}

impl ApiErr {
    fn other(msg: impl Into<String>) -> ApiErr {
        ApiErr {
            code: 0,
            msg: msg.into(),
        }
    }
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn http_get(
    proxy: Option<&str>,
    url: &str,
    timeout: u64,
    headers: &[(&str, &str)],
) -> Result<(u16, String), String> {
    let mut builder = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36");
    if let Some(p) = proxy {
        if let Ok(pr) = ureq::Proxy::new(p) {
            builder = builder.proxy(pr);
        }
    }
    let agent = builder.build();
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.call() {
        Ok(resp) => {
            let code = resp.status();
            let body = resp.into_string().map_err(|e| e.to_string())?;
            Ok((code, body))
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Ok((code, body))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn http_bytes(proxy: Option<&str>, url: &str, timeout: u64) -> Result<Vec<u8>, String> {
    let mut builder = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36");
    if let Some(p) = proxy {
        if let Ok(pr) = ureq::Proxy::new(p) {
            builder = builder.proxy(pr);
        }
    }
    let agent = builder.build();
    match agent.get(url).call() {
        Ok(resp) => {
            let mut v = Vec::new();
            resp.into_reader()
                .read_to_end(&mut v)
                .map_err(|e| e.to_string())?;
            Ok(v)
        }
        Err(e) => Err(e.to_string()),
    }
}

fn cid_cell() -> &'static Mutex<String> {
    static CELL: OnceLock<Mutex<String>> = OnceLock::new();
    CELL.get_or_init(|| {
        let cid = fs::read_to_string(cfg("soundcloud.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("client_id")?.as_str().map(str::to_string))
            .unwrap_or_else(|| DEFAULT_CID.to_string());
        Mutex::new(cid)
    })
}

fn cid() -> String {
    cid_cell().lock().unwrap().clone()
}

fn set_cid(c: &str) {
    *cid_cell().lock().unwrap() = c.to_string();
    save_json(
        &cfg("soundcloud.json"),
        &json!({"client_id": c, "ts": now_secs() as i64}),
    );
}

fn refresh_cid(proxy: Option<&str>) -> Option<String> {
    let (code, html) = http_get(
        proxy,
        "https://r.jina.ai/https://soundcloud.com/",
        40,
        &[("X-Return-Format", "html")],
    )
    .ok()?;
    if code != 200 {
        return None;
    }
    let assets = regex::Regex::new(r#"https://a-v2\.sndcdn\.com/assets/[^"' ]+\.js"#).ok()?;
    let cidre = regex::Regex::new(r#"client_id\s*:\s*"([0-9a-zA-Z]{32})"#).ok()?;
    for m in assets.find_iter(&html).take(10) {
        if let Ok((200, js)) = http_get(proxy, m.as_str(), 20, &[]) {
            if let Some(cap) = cidre.captures(&js) {
                let c = cap[1].to_string();
                set_cid(&c);
                return Some(c);
            }
        }
    }
    None
}

fn api(
    proxy: Option<&str>,
    path: &str,
    params: &[(&str, &str)],
) -> Result<Value, ApiErr> {
    let mut qs = String::new();
    for (k, v) in params {
        if !qs.is_empty() {
            qs.push('&');
        }
        qs.push_str(&format!("{}={}", enc(k), enc(v)));
    }
    if !qs.is_empty() {
        qs.push('&');
    }
    qs.push_str(&format!("client_id={}", enc(&cid())));
    let url = format!("{}{}?{}", API, path, qs);
    let (code, body) = http_get(proxy, &url, 25, &[("Accept", "application/json")])
        .map_err(ApiErr::other)?;
    if code == 401 && refresh_cid(proxy).is_some() {
        return api(proxy, path, params);
    }
    if !(200..300).contains(&code) {
        return Err(ApiErr {
            code,
            msg: format!("HTTP {}", code),
        });
    }
    serde_json::from_str(&body).map_err(|e| ApiErr::other(e.to_string()))
}

fn api_url(proxy: Option<&str>, url: &str) -> Result<Value, ApiErr> {
    let sep = if url.contains('?') { '&' } else { '?' };
    let full = format!("{}{}client_id={}", url, sep, enc(&cid()));
    let (code, body) = http_get(proxy, &full, 25, &[("Accept", "application/json")])
        .map_err(ApiErr::other)?;
    if code == 401 && refresh_cid(proxy).is_some() {
        return api_url(proxy, url);
    }
    if !(200..300).contains(&code) {
        return Err(ApiErr {
            code,
            msg: format!("HTTP {}", code),
        });
    }
    serde_json::from_str(&body).map_err(|e| ApiErr::other(e.to_string()))
}

// ─────────────────────── SoundCloud ───────────────────────

enum StreamErr {
    Blocked,
    Other(String),
}

fn track_from_json(t: &Value) -> Track {
    Track {
        id: t.get("id").and_then(Value::as_i64).unwrap_or(0),
        title: t
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string(),
        user: t
            .get("user")
            .and_then(|u| u.get("username"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        ms: t.get("duration").and_then(Value::as_i64).unwrap_or(0),
        raw: Some(t.clone()),
    }
}

fn search_tracks(proxy: Option<&str>, q: &str) -> Result<Vec<Track>, String> {
    let d = api(
        proxy,
        "/search/tracks",
        &[("q", q), ("limit", "20"), ("linked_partitioning", "1")],
    )
    .map_err(|e| e.msg)?;
    let mut out = Vec::new();
    if let Some(items) = d.get("collection").and_then(Value::as_array) {
        for t in items {
            out.push(track_from_json(t));
        }
    }
    Ok(out)
}

fn fetch_likes(proxy: Option<&str>, name: &str) -> Result<(String, Vec<Track>), String> {
    let d = api(proxy, "/search/users", &[("q", name), ("limit", "5")]).map_err(|e| e.msg)?;
    let users = d
        .get("collection")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let u = users.first().ok_or("пользователь не найден")?;
    let uname = u
        .get("username")
        .and_then(Value::as_str)
        .unwrap_or(name)
        .to_string();
    let uid = u.get("id").and_then(Value::as_i64).unwrap_or(0);
    let likes = api(
        proxy,
        &format!("/users/{}/likes", uid),
        &[("limit", "50")],
    )
    .map_err(|e| e.msg)?;
    let mut out = Vec::new();
    if let Some(items) = likes.get("collection").and_then(Value::as_array) {
        for item in items {
            if let Some(t) = item.get("track").filter(|t| t.get("id").is_some()) {
                out.push(track_from_json(t));
            }
        }
    }
    Ok((uname, out))
}

fn stream_url(proxy: Option<&str>, t: &Track) -> Result<String, StreamErr> {
    let raw = match &t.raw {
        Some(r) => r.clone(),
        None => api(proxy, &format!("/tracks/{}", t.id), &[])
            .map_err(|e| StreamErr::Other(e.msg))?,
    };
    let mut trs: Vec<Value> = raw
        .get("media")
        .and_then(|m| m.get("transcodings"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    trs.sort_by_key(|tr| {
        let p = tr
            .get("format")
            .and_then(|f| f.get("protocol"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if p == "progressive" {
            0
        } else {
            1
        }
    });
    let mut blocked = false;
    for tr in &trs {
        let Some(url) = tr.get("url").and_then(Value::as_str) else {
            continue;
        };
        match api_url(proxy, url) {
            Ok(d) => {
                if let Some(u) = d.get("url").and_then(Value::as_str) {
                    return Ok(u.to_string());
                }
            }
            Err(e) => {
                if e.code == 403 || e.code == 404 {
                    blocked = true;
                }
            }
        }
    }
    if blocked {
        Err(StreamErr::Blocked)
    } else {
        Err(StreamErr::Other("поток не найден".into()))
    }
}

// ─────────────────────── mpv ───────────────────────

#[cfg(unix)]
mod ipc {
    use std::io::{self, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    pub struct Conn {
        stream: UnixStream,
    }

    impl Conn {
        pub fn connect(addr: &str) -> io::Result<Conn> {
            Ok(Conn {
                stream: UnixStream::connect(addr)?,
            })
        }

        pub fn send(&mut self, data: &[u8]) -> io::Result<()> {
            self.stream.write_all(data)
        }

        pub fn read_timeout(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
            self.stream.set_read_timeout(Some(timeout))?;
            self.stream.read(buf)
        }
    }
}

#[cfg(windows)]
mod ipc {
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::{self, BufRead, BufReader, Write};
    use std::os::windows::io::FromRawHandle;
    use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
    use std::thread;
    use std::time::Duration;

    pub struct Conn {
        file: File,
        lines: Receiver<String>,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sa: *mut c_void,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> *mut c_void;
    }

    fn open_pipe(path: &str) -> io::Result<File> {
        const GENERIC_READ_WRITE: u32 = 0x8000_0000 | 0x4000_0000;
        const FILE_SHARE_READ_WRITE: u32 = 0x1 | 0x2;
        const OPEN_EXISTING: u32 = 3;
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ_WRITE,
                FILE_SHARE_READ_WRITE,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { File::from_raw_handle(handle) })
    }

    impl Conn {
        pub fn connect(addr: &str) -> io::Result<Conn> {
            let file = open_pipe(addr)?;
            let reader = BufReader::new(file.try_clone()?);
            let (tx, rx) = channel::<String>();
            thread::spawn(move || {
                for line in reader.lines() {
                    match line {
                        Ok(l) => {
                            if tx.send(l).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
            Ok(Conn { file, lines: rx })
        }

        pub fn send(&mut self, data: &[u8]) -> io::Result<()> {
            self.file.write_all(data)?;
            self.file.flush()
        }

        pub fn recv_line(&mut self, timeout: Duration) -> io::Result<Option<String>> {
            match self.lines.recv_timeout(timeout) {
                Ok(line) => Ok(Some(line)),
                Err(RecvTimeoutError::Timeout) => Ok(None),
                Err(RecvTimeoutError::Disconnected) => {
                    Err(io::Error::new(io::ErrorKind::UnexpectedEof, "mpv закрыл канал"))
                }
            }
        }
    }
}

fn mpv_target() -> String {
    let pid = std::process::id();
    #[cfg(unix)]
    {
        format!("/tmp/ember-mpv-{}-{}.sock", unsafe { libc::getuid() }, pid)
    }
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\ember-mpv-{}", pid)
    }
}

struct Mpv {
    addr: String,
    child: Option<Child>,
    conn: Option<ipc::Conn>,
    #[cfg_attr(windows, allow(dead_code))]
    buf: Vec<u8>,
    rid: u64,
}

impl Mpv {
    fn new(proxy: Option<&str>) -> Mpv {
        let addr = mpv_target();
        #[cfg(unix)]
        let _ = fs::remove_file(&addr);
        let mut cmd = Command::new("mpv");
        cmd.arg("--no-video")
            .arg("--idle=yes")
            .arg("--really-quiet")
            .arg("--no-terminal")
            .arg(format!("--input-ipc-server={}", addr))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(p) = proxy {
            cmd.arg(format!("--http-proxy={}", p));
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let child = cmd.spawn().ok();
        let mut m = Mpv {
            addr,
            child,
            conn: None,
            buf: Vec::new(),
            rid: 0,
        };
        let mut last_err = None;
        for _ in 0..150 {
            match m.connect() {
                Ok(()) => {
                    last_err = None;
                    break;
                }
                Err(e) => last_err = Some(e),
            }
            thread::sleep(Duration::from_millis(100));
        }
        if m.conn.is_none() && env::var("EMBER_IPC_DEBUG").is_ok() {
            eprintln!(
                "ipc: {} не подключён: {}",
                m.addr,
                last_err.map(|e| e.to_string()).unwrap_or_default()
            );
            if let Some(c) = m.child.as_mut() {
                eprintln!("mpv статус: {:?}", c.try_wait());
            }
        }
        m
    }

    fn connect(&mut self) -> io::Result<()> {
        self.conn = Some(ipc::Conn::connect(&self.addr)?);
        self.buf.clear();
        Ok(())
    }

    #[cfg(unix)]
    fn take_line(&mut self) -> Option<String> {
        let pos = self.buf.iter().position(|&b| b == b'\n')?;
        let line: Vec<u8> = self.buf.drain(..=pos).collect();
        Some(String::from_utf8_lossy(&line[..line.len().saturating_sub(1)]).into_owned())
    }

    #[cfg(unix)]
    fn next_line(&mut self, timeout: Duration) -> io::Result<Option<String>> {
        loop {
            if let Some(line) = self.take_line() {
                return Ok(Some(line));
            }
            let conn = match self.conn.as_mut() {
                Some(c) => c,
                None => {
                    return Err(io::Error::new(
                        io::ErrorKind::NotConnected,
                        "нет соединения",
                    ))
                }
            };
            let mut tmp = [0u8; 8192];
            match conn.read_timeout(&mut tmp, timeout) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "mpv закрыл сокет",
                    ))
                }
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut =>
                {
                    return Ok(None)
                }
                Err(e) => return Err(e),
            }
        }
    }

    #[cfg(windows)]
    fn next_line(&mut self, timeout: Duration) -> io::Result<Option<String>> {
        match self.conn.as_mut() {
            Some(c) => c.recv_line(timeout),
            None => Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "нет соединения",
            )),
        }
    }

    fn cmd(&mut self, args: &[&str], timeout_ms: u64) -> Option<Value> {
        'attempts: for attempt in 0..2 {
            if self.conn.is_none() && self.connect().is_err() {
                if attempt == 1 {
                    return None;
                }
                continue;
            }
            self.rid += 1;
            let rid = self.rid;
            let msg = json!({"command": args, "request_id": rid}).to_string() + "\n";
            let sent = match self.conn.as_mut() {
                Some(c) => c.send(msg.as_bytes()).is_ok(),
                None => false,
            };
            if !sent {
                self.conn = None;
                continue;
            }
            let start = Instant::now();
            loop {
                let elapsed = start.elapsed().as_millis() as u64;
                if elapsed >= timeout_ms {
                    self.conn = None;
                    continue 'attempts;
                }
                let remaining = Duration::from_millis((timeout_ms - elapsed).max(50));
                match self.next_line(remaining) {
                    Ok(Some(line)) => {
                        if let Ok(v) = serde_json::from_str::<Value>(&line) {
                            if v.get("request_id").and_then(Value::as_u64) == Some(rid) {
                                return Some(v);
                            }
                        }
                    }
                    Ok(None) => {
                        self.conn = None;
                        continue 'attempts;
                    }
                    Err(_) => {
                        self.conn = None;
                        continue 'attempts;
                    }
                }
            }
        }
        None
    }

    fn prop(&mut self, name: &str) -> Option<Value> {
        let v = self.cmd(&["get_property", name], 1000)?;
        v.get("data").cloned()
    }

    fn play(&mut self, url: &str) {
        self.cmd(&["loadfile", url, "replace"], 2000);
    }

    fn quit(&mut self) {
        self.cmd(&["quit"], 300);
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        #[cfg(unix)]
        let _ = fs::remove_file(&self.addr);
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        self.quit();
    }
}

// ─────────────────────── действия ───────────────────────

fn do_search(app: &Arc<App>, q: String) {
    app.status("поиск…");
    let app = Arc::clone(app);
    thread::spawn(move || match search_tracks(app.proxy.as_deref(), &q) {
        Ok(v) => {
            let mut s = app.st.lock().unwrap();
            s.results = v;
            s.sel[0] = 0;
            s.off[0] = 0;
            s.view = View::Results;
            s.status = format!("найдено: {}", s.results.len());
        }
        Err(e) => app.status(format!("ошибка: {}", e)),
    });
}

fn load_likes(app: &Arc<App>, name: String) {
    app.status("загружаю лайки…");
    let app = Arc::clone(app);
    thread::spawn(move || match fetch_likes(app.proxy.as_deref(), &name) {
        Ok((user, v)) => {
            let mut s = app.st.lock().unwrap();
            s.results = v;
            s.sel[0] = 0;
            s.off[0] = 0;
            s.view = View::Results;
            s.status = format!("лайки {}: {}", user, s.results.len());
        }
        Err(e) => app.status(format!("ошибка: {}", e)),
    });
}

fn start_track(app: &Arc<App>, t: Track, ctx: &[Track], idx: i64) -> bool {
    match stream_url(app.proxy.as_deref(), &t) {
        Ok(url) if !url.is_empty() => {
            app.mpv.lock().unwrap().play(&url);
            let mut s = app.st.lock().unwrap();
            s.blocked = false;
            s.has_playing = true;
            s.now = format!("{} — {}", t.title, t.user);
            s.cover = None;
            s.cover_px = None;
            s.playing = Some(t.clone());
            s.playing_ctx = ctx.to_vec();
            s.playing_idx = idx;
            s.anchor_pos = 0.0;
            s.anchor_time = now_secs();
            s.reloading = false;
            s.status = "играет".into();
            drop(s);
            prepare_cover(app, t);
            true
        }
        Ok(_) => {
            app.status("не удалось получить поток");
            false
        }
        Err(StreamErr::Blocked) => {
            let mut s = app.st.lock().unwrap();
            s.blocked = true;
            s.status = "SoundCloud отдаёт 403 — нужен VPN (r = повтор)".into();
            false
        }
        Err(StreamErr::Other(e)) => {
            app.status(format!("ошибка: {}", e));
            false
        }
    }
}

fn cover_url(raw: &Value) -> Option<String> {
    if let Some(a) = raw.get("artwork_url").and_then(Value::as_str) {
        if !a.is_empty() {
            return Some(a.replace("-large.", "-t500x500.").replace("-large", "-t500x500"));
        }
    }
    raw.get("user")
        .and_then(|u| u.get("avatar_url"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn cover_thumb(path: &Path) -> Option<(u32, u32, Vec<[u8; 3]>)> {
    let img = image::open(path).ok()?;
    let small = img
        .resize_exact(48, 48, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let (w, h) = small.dimensions();
    let px = small.pixels().map(|p| [p[0], p[1], p[2]]).collect();
    Some((w, h, px))
}

fn set_cover(s: &mut State, id: i64, path: PathBuf) {
    if s.playing.as_ref().map(|p| p.id) == Some(id) {
        s.cover_px = cover_thumb(&path);
        s.cover = Some(path);
    }
}

fn prepare_cover(app: &Arc<App>, t: Track) {
    let dbg = env::var("EMBER_COVER_DEBUG").is_ok();
    let dir = cache_dir().join("covers");
    let _ = fs::create_dir_all(&dir);
    let png = dir.join(format!("{}.png", t.id));
    if png.exists() {
        let mut s = app.st.lock().unwrap();
        set_cover(&mut s, t.id, png);
        return;
    }
    let app = Arc::clone(app);
    thread::spawn(move || {
        let raw = match &t.raw {
            Some(r) => r.clone(),
            None => match api(app.proxy.as_deref(), &format!("/tracks/{}", t.id), &[]) {
                Ok(v) => v,
                Err(e) => {
                    if dbg { eprintln!("cover {}: track: {}", t.id, e.msg); }
                    return;
                }
            },
        };
        let Some(url) = cover_url(&raw) else {
            if dbg { eprintln!("cover {}: нет artwork_url", t.id); }
            return;
        };
        if dbg { eprintln!("cover {}: {}", t.id, url); }
        let bytes = match http_bytes(app.proxy.as_deref(), &url, 12) {
            Ok(b) => b,
            Err(e) => {
                if dbg { eprintln!("cover {}: http через прокси: {}", t.id, e); }
                match http_bytes(None, &url, 12) {
                    Ok(b) => b,
                    Err(e2) => {
                        if dbg { eprintln!("cover {}: http напрямую: {}", t.id, e2); }
                        return;
                    }
                }
            }
        };
        // декодируем jpeg и пишем png сами — внешний ImageMagick не нужен
        let img = match image::load_from_memory(&bytes) {
            Ok(i) => i,
            Err(e) => {
                if dbg { eprintln!("cover {}: decode: {}", t.id, e); }
                return;
            }
        };
        let img = if img.width() > 512 || img.height() > 512 {
            img.resize(512, 512, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let mut png_bytes: Vec<u8> = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut png_bytes);
        if img.write_to(&mut cursor, image::ImageFormat::Png).is_err() {
            return;
        }
        if fs::write(&png, &png_bytes).is_ok() {
            if dbg { eprintln!("cover {}: записана {}", t.id, png.display()); }
            let mut s = app.st.lock().unwrap();
            set_cover(&mut s, t.id, png.clone());
        } else if dbg {
            eprintln!("cover {}: не записалась", t.id);
        }
    });
}

fn play_from(app: &Arc<App>, ctx: Vec<Track>, idx: i64) {
    if idx < 0 || idx as usize >= ctx.len() {
        return;
    }
    let t = ctx[idx as usize].clone();
    app.status("получаю поток…");
    let app = Arc::clone(app);
    thread::spawn(move || {
        start_track(&app, t, &ctx, idx);
    });
}

fn reload_stream(app: &Arc<App>, pos: f64) {
    let t = match app.st.lock().unwrap().playing.clone() {
        Some(t) => t,
        None => return,
    };
    {
        let mut s = app.st.lock().unwrap();
        s.reloading = true;
        s.reload_started = now_secs();
    }
    let app = Arc::clone(app);
    thread::spawn(move || match stream_url(app.proxy.as_deref(), &t) {
        Ok(u) if !u.is_empty() => {
            app.mpv.lock().unwrap().play(&u);
            thread::sleep(Duration::from_millis(600));
            if pos > 1.0 {
                app.mpv
                    .lock()
                    .unwrap()
                    .cmd(&["seek", &format!("{}", pos), "absolute"], 1000);
            }
            let mut s = app.st.lock().unwrap();
            s.anchor_pos = pos;
            s.anchor_time = now_secs();
            s.reloading = false;
            s.status = "поток переподключён".into();
        }
        Ok(_) => {
            let mut s = app.st.lock().unwrap();
            s.reloading = false;
            s.status = "поток не получен, повтор…".into();
        }
        Err(StreamErr::Blocked) => {
            let mut s = app.st.lock().unwrap();
            s.blocked = true;
            s.reloading = false;
            s.status = "SoundCloud отдаёт 403 — нужен VPN (r = повтор)".into();
        }
        Err(StreamErr::Other(e)) => {
            let mut s = app.st.lock().unwrap();
            s.reloading = false;
            s.status = format!("ошибка: {}", e);
        }
    });
}

fn poll_mpv(app: &Arc<App>) -> Value {
    let mut m = app.mpv.lock().unwrap();
    let mut map = serde_json::Map::new();
    for key in [
        "time-pos",
        "duration",
        "pause",
        "volume",
        "idle-active",
        "eof-reached",
        "paused-for-cache",
    ] {
        map.insert(key.to_string(), m.prop(key).unwrap_or(Value::Null));
    }
    Value::Object(map)
}

fn watchdog(app: &Arc<App>, pr: &Value) {
    let mut act_next: Option<(Vec<Track>, i64)> = None;
    let mut act_reload: Option<f64> = None;
    {
        let mut s = app.st.lock().unwrap();
        if !s.has_playing || s.blocked {
            return;
        }
        if s.reloading {
            if now_secs() - s.reload_started > 8.0 {
                s.reloading = false;
            }
            return;
        }
        let idle = pr
            .get("idle-active")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let eof = pr.get("eof-reached").and_then(Value::as_bool).unwrap_or(false);
        if idle || eof {
            s.has_playing = false;
            let nxt = s.playing_idx + 1;
            if nxt >= 0 && (nxt as usize) < s.playing_ctx.len() {
                act_next = Some((s.playing_ctx.clone(), nxt));
            } else {
                s.now.clear();
                s.status = "очередь закончилась".into();
            }
        } else if pr.get("pause").and_then(Value::as_bool).unwrap_or(false) {
            if let Some(p) = pr.get("time-pos").and_then(Value::as_f64) {
                s.anchor_pos = p;
                s.anchor_time = now_secs();
            }
        } else if let Some(pos) = pr.get("time-pos").and_then(Value::as_f64) {
            if s.anchor_pos.is_nan() || (pos - s.anchor_pos).abs() > 0.4 {
                s.anchor_pos = pos;
                s.anchor_time = now_secs();
            } else if now_secs() - s.anchor_time > 10.0 {
                act_reload = Some(pos);
            }
        } else if now_secs() - s.anchor_time > 12.0 {
            act_reload = Some(s.anchor_pos.max(0.0));
        }
    }
    if let Some((ctx, idx)) = act_next {
        play_from(app, ctx, idx);
    }
    if let Some(pos) = act_reload {
        reload_stream(app, pos);
    }
}

// ─────────────────────── отрисовка ───────────────────────

struct Snap {
    results: Vec<Track>,
    queue: Vec<Track>,
    view: View,
    sel: usize,
    off: usize,
    query: String,
    prompt: Option<Prompt>,
    buf: String,
    status: String,
    now: String,
    playing_id: i64,
    cover: bool,
    cover_px: Option<(u32, u32, Vec<[u8; 3]>)>,
    eq: Vec<u8>,
}

fn snapshot(app: &Arc<App>, rows: usize) -> Snap {
    let mut s = app.st.lock().unwrap();
    let vi = if s.view == View::Results { 0 } else { 1 };
    let n = if vi == 0 {
        s.results.len()
    } else {
        s.queue.len()
    };
    let rows = rows.max(1);
    if s.sel[vi] >= n && n > 0 {
        s.sel[vi] = n - 1;
    }
    if s.sel[vi] < s.off[vi] {
        s.off[vi] = s.sel[vi];
    }
    if s.sel[vi] >= s.off[vi] + rows {
        s.off[vi] = s.sel[vi] + 1 - rows;
    }
    Snap {
        results: s.results.clone(),
        queue: s.queue.clone(),
        view: s.view,
        sel: s.sel[vi],
        off: s.off[vi],
        query: s.query.clone(),
        prompt: s.prompt,
        buf: s.buf.clone(),
        status: s.status.clone(),
        now: s.now.clone(),
        playing_id: s.playing.as_ref().map(|t| t.id).unwrap_or(0),
        cover: s.cover.is_some(),
        cover_px: if app.kitty { None } else { s.cover_px.clone() },
        eq: s.eq.clone(),
    }
}

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn nowplaying_json(app: &Arc<App>, pr: &Value) -> String {
    let sock = app.mpv.lock().unwrap().addr.clone();
    let s = app.st.lock().unwrap();
    let (title, user) = s
        .playing
        .as_ref()
        .map(|t| (t.title.clone(), t.user.clone()))
        .unwrap_or_default();
    json!({
        "title": title,
        "user": user,
        "now": s.now,
        "playing": s.has_playing,
        "paused": pr.get("pause").and_then(Value::as_bool).unwrap_or(false),
        "pos": pr.get("time-pos").and_then(Value::as_f64).unwrap_or(0.0),
        "dur": pr.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
        "sock": sock,
        "ts": now_secs() as i64,
    })
    .to_string()
}

#[cfg(unix)]
fn start_eq(app: &Arc<App>) {
    use std::io::BufRead;
    let dir = cache_dir();
    let _ = fs::create_dir_all(&dir);
    let conf = dir.join("cava-player.conf");
    let text = "[general]\nbars = 12\nframerate = 30\n                [output]\nmethod = raw\nraw_target = /dev/stdout\n                data_format = ascii\nascii_max_range = 7\n                bar_delim = ;\nframe_delim = \\n\n";
    if fs::write(&conf, text).is_err() {
        return;
    }
    let child = Command::new("cava")
        .arg("-p")
        .arg(&conf)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return;
    };
    let stdout = child.stdout.take();
    *app.cava.lock().unwrap() = Some(child);
    if let Some(out) = stdout {
        let app2 = Arc::clone(app);
        thread::spawn(move || {
            let reader = std::io::BufReader::new(out);
            let mut last = Instant::now() - Duration::from_secs(1);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let vals: Vec<u8> = line
                    .trim()
                    .split(';')
                    .filter_map(|v| v.parse::<u8>().ok())
                    .collect();
                if vals.is_empty() || last.elapsed() < Duration::from_millis(80) {
                    continue;
                }
                last = Instant::now();
                let mut s = app2.st.lock().unwrap();
                s.eq = vals;
            }
        });
    }
}

fn sample_rgb(px: &[[u8; 3]], pw: u32, ph: u32, x: u32, y: u32, cw: u32, ch: u32) -> [u8; 3] {
    let sx = (x.saturating_mul(pw) / cw.max(1)).min(pw.saturating_sub(1));
    let sy = (y.saturating_mul(ph) / ch.max(1)).min(ph.saturating_sub(1));
    px[(sy * pw + sx) as usize]
}

fn ui(f: &mut Frame, app: &Arc<App>, pr: &Value) {
    let area = f.area();
    if area.height < 10 || area.width < 40 {
        f.render_widget(
            Paragraph::new("20XX MUSIC — окно слишком маленькое")
                .style(Style::new().fg(ACCENT)),
            area,
        );
        return;
    }
    let w = area.width;
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(area);

    let snap = snapshot(app, chunks[4].height as usize);
    let content = chunks[4];
    let can_art = snap.cover && (app.kitty || snap.cover_px.is_some());
    let art = if can_art && content.width >= 78 && content.height >= 8 {
        let rows = content.height.min(14);
        let cols = rows
            .saturating_mul(2)
            .min(content.width.saturating_sub(45));
        if cols >= 16 {
            Some(Rect::new(
                content.x + content.width - cols,
                content.y,
                cols,
                rows,
            ))
        } else {
            None
        }
    } else {
        None
    };
    *app.art.lock().unwrap() = art;
    let list_w = art.map(|r| r.x).unwrap_or(w);
    let buf = f.buffer_mut();

    buf.set_stringn(0, 0, " MUSIC ", w as usize, Style::new().fg(ACCENT));
    let label = match snap.view {
        View::Results => "РЕЗУЛЬТАТЫ".to_string(),
        View::Queue => format!("ОЧЕРЕДЬ {}", snap.queue.len()),
    };
    let label_len = label.chars().count() as u16;
    let dashes = (w as i32 - 22 - label_len as i32).max(0) as usize;
    let mid = format!(" · SOUNDCLOUD {}", "─".repeat(dashes));
    buf.set_stringn(7, 0, &mid, w.saturating_sub(7) as usize, Style::new().fg(DIM));
    if w > label_len + 1 {
        buf.set_stringn(
            w - label_len - 1,
            0,
            &label,
            (label_len + 1) as usize,
            Style::new().fg(DIM),
        );
    }

    let search = if snap.prompt == Some(Prompt::Search) {
        format!("поиск: {}_", snap.buf)
    } else {
        format!("поиск: {}", snap.query)
    };
    buf.set_stringn(1, 1, &search, w.saturating_sub(2) as usize, Style::new().fg(ACCENT2));

    let (line2, style2) = match snap.prompt {
        Some(Prompt::Likes) => (format!("ник SoundCloud: {}_", snap.buf), Style::new().fg(ACCENT)),
        Some(Prompt::Save) | Some(Prompt::Load) => {
            (format!("имя плейлиста: {}_", snap.buf), Style::new().fg(ACCENT))
        }
        _ => (snap.status.clone(), Style::new().fg(DIM)),
    };
    buf.set_stringn(1, 2, &line2, w.saturating_sub(2) as usize, style2);

    let list = if snap.view == View::Results {
        &snap.results
    } else {
        &snap.queue
    };
    let list_area = chunks[4];
    for i in 0..list_area.height {
        let idx = snap.off + i as usize;
        if idx >= list.len() {
            break;
        }
        let t = &list[idx];
        let mark = if snap.playing_id != 0 && t.id == snap.playing_id {
            "▶"
        } else {
            " "
        };
        let text = format!(" {}{:2}. {} — {}", mark, idx + 1, t.title, t.user);
        let style = if idx == snap.sel {
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)
        } else {
            Style::new()
        };
        buf.set_stringn(0, list_area.y + i, &text, list_w as usize, style);
    }

    let paused = pr.get("pause").and_then(Value::as_bool).unwrap_or(false);
    let now_txt = if snap.now.is_empty() {
        "ничего не играет".to_string()
    } else {
        snap.now.clone()
    };
    let prefix = if paused { " ❚❚ " } else { " ▶ " };
    buf.set_stringn(
        0,
        chunks[6].y,
        &format!("{}{}", prefix, now_txt),
        w.saturating_sub(2) as usize,
        Style::new().fg(ACCENT),
    );

    let hint = " / поиск · Tab · u лайки · Enter · a+ · d− · s/l · q ";
    buf.set_stringn(0, chunks[9].y, hint, w as usize, Style::new().fg(DIM));

    // прогресс-бар
    let pos = pr.get("time-pos").and_then(Value::as_f64).unwrap_or(0.0);
    let dur = pr.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    let vol = pr.get("volume").and_then(Value::as_f64).unwrap_or(0.0);
    let barw = (w as i32 - 26).max(10) as usize;
    let frac = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) } else { 0.0 };
    let filled = ((barw as f64) * frac) as usize;
    let mut spans: Vec<Span> = vec![Span::raw("[")];
    if filled > 0 {
        spans.push(Span::styled("█".repeat(filled), Style::new().fg(ACCENT)));
    }
    if barw > filled {
        spans.push(Span::styled(
            "░".repeat(barw - filled),
            Style::new().fg(DIM),
        ));
    }
    spans.push(Span::raw(format!(
        "] {}/{} vol {}%",
        fmt_time(pos),
        fmt_time(dur),
        vol.round() as i64
    )));
    let bar_area = Rect::new(1, chunks[7].y, w.saturating_sub(1), 1);
    f.render_widget(Paragraph::new(Line::from(spans)), bar_area);

    // эквалайзер
    if !snap.eq.is_empty() {
        let glyphs = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
        let bars: String = snap
            .eq
            .iter()
            .take(14)
            .map(|v| glyphs[(*v as usize).min(7)])
            .collect();
        let bw = bars.chars().count() as u16;
        if w > bw + 2 {
            f.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    bars,
                    Style::new().fg(ACCENT2),
                ))),
                Rect::new(w - bw - 1, chunks[5].y, bw, 1),
            );
        }
    }

    // обложка полублоками — для Windows и терминалов без kitty
    if !app.kitty {
        if let (Some(art), Some((pw, ph, px))) = (art, snap.cover_px.as_ref()) {
            let cw = art.width.max(1) as u32;
            let ch = (art.height as u32).saturating_mul(2).max(1);
            for cy in 0..art.height {
                let mut spans = Vec::with_capacity(art.width as usize);
                for cx in 0..art.width {
                    let top = sample_rgb(px, *pw, *ph, cx as u32, cy as u32 * 2, cw, ch);
                    let bot = sample_rgb(px, *pw, *ph, cx as u32, cy as u32 * 2 + 1, cw, ch);
                    spans.push(Span::styled(
                        "▀",
                        Style::new()
                            .fg(Color::Rgb(top[0], top[1], top[2]))
                            .bg(Color::Rgb(bot[0], bot[1], bot[2])),
                    ));
                }
                f.render_widget(
                    Paragraph::new(Line::from(spans)),
                    Rect::new(art.x, art.y + cy, art.width, 1),
                );
            }
        }
    }
}

// ─────────────────────── ввод ───────────────────────

fn do_prompt_action(app: &Arc<App>, p: Prompt, name: String) {
    if name.is_empty() {
        return;
    }
    match p {
        Prompt::Search => {
            {
                let mut s = app.st.lock().unwrap();
                s.query = name.clone();
            }
            do_search(app, name);
        }
        Prompt::Likes => load_likes(app, name),
        Prompt::Save => {
            let mut s = app.st.lock().unwrap();
            let items: Vec<Track> = s.queue.iter().map(brief).collect();
            let n = items.len();
            s.playlists.insert(name.clone(), items);
            s.status = format!("плейлист сохранён: {} ({})", name, n);
            save_playlists(&s);
        }
        Prompt::Load => {
            let mut s = app.st.lock().unwrap();
            if let Some(list) = s.playlists.get(&name).cloned() {
                s.queue = list;
                s.sel[1] = 0;
                s.off[1] = 0;
                s.view = View::Queue;
                s.status = format!("загружен плейлист: {} ({})", name, s.queue.len());
                save_queue(&s);
            } else {
                let names = if s.playlists.is_empty() {
                    "нет".to_string()
                } else {
                    s.playlists.keys().cloned().collect::<Vec<_>>().join(", ")
                };
                s.status = format!("нет плейлиста «{}». Есть: {}", name, names);
            }
        }
    }
}

fn on_key(app: &Arc<App>, key: KeyEvent, running: &mut bool) {
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('c'))
    {
        *running = false;
        return;
    }

    // режим ввода
    let prompt = app.st.lock().unwrap().prompt;
    if let Some(p) = prompt {
        let mut action: Option<(Prompt, String)> = None;
        {
            let mut s = app.st.lock().unwrap();
            match key.code {
                KeyCode::Enter => {
                    let name = s.buf.trim().to_string();
                    s.prompt = None;
                    s.buf.clear();
                    action = Some((p, name));
                }
                KeyCode::Esc => {
                    s.prompt = None;
                    s.buf.clear();
                }
                KeyCode::Backspace => {
                    s.buf.pop();
                }
                KeyCode::Char(c) if !c.is_control() => s.buf.push(c),
                _ => {}
            }
        }
        if let Some((p, name)) = action {
            do_prompt_action(app, p, name);
        }
        return;
    }

    let vi = {
        let s = app.st.lock().unwrap();
        if s.view == View::Results {
            0
        } else {
            1
        }
    };

    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => *running = false,
        KeyCode::Char('/') => {
            let mut s = app.st.lock().unwrap();
            s.query.clear();
            s.prompt = Some(Prompt::Search);
            s.buf.clear();
        }
        KeyCode::Tab => {
            let mut s = app.st.lock().unwrap();
            s.view = if s.view == View::Results {
                View::Queue
            } else {
                View::Results
            };
            s.status = if s.view == View::Queue {
                "очередь".into()
            } else {
                "результаты".into()
            };
        }
        KeyCode::Up | KeyCode::Char('k') => {
            let mut s = app.st.lock().unwrap();
            s.sel[vi] = s.sel[vi].saturating_sub(1);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            let mut s = app.st.lock().unwrap();
            let n = if vi == 0 {
                s.results.len()
            } else {
                s.queue.len()
            };
            if n > 0 {
                s.sel[vi] = (s.sel[vi] + 1).min(n - 1);
            }
        }
        KeyCode::Enter => {
            let (ctx, idx) = {
                let s = app.st.lock().unwrap();
                let ctx = if vi == 0 {
                    s.results.clone()
                } else {
                    s.queue.clone()
                };
                (ctx, s.sel[vi] as i64)
            };
            if !ctx.is_empty() {
                play_from(app, ctx, idx);
            }
        }
        KeyCode::Char(' ') => {
            app.mpv.lock().unwrap().cmd(&["cycle", "pause"], 1000);
        }
        KeyCode::Char('a') => {
            let mut s = app.st.lock().unwrap();
            if s.view == View::Results {
                if let Some(t) = s.results.get(s.sel[0]).cloned() {
                    s.queue.push(brief(&t));
                    s.status = format!("в очереди: {}", s.queue.len());
                    save_queue(&s);
                }
            } else {
                s.status = "уже в очереди".into();
            }
        }
        KeyCode::Char('A') => {
            let mut s = app.st.lock().unwrap();
            if !s.results.is_empty() {
                let items: Vec<Track> = s.results.iter().map(brief).collect();
                s.queue.extend(items);
                s.status = format!("в очереди: {}", s.queue.len());
                save_queue(&s);
            }
        }
        KeyCode::Char('d') => {
            let mut s = app.st.lock().unwrap();
            if s.view == View::Queue && s.sel[1] < s.queue.len() {
                let idx = s.sel[1];
                s.queue.remove(idx);
                if s.sel[1] >= s.queue.len() {
                    s.sel[1] = s.queue.len().saturating_sub(1);
                }
                s.status = format!("в очереди: {}", s.queue.len());
                save_queue(&s);
            }
        }
        KeyCode::Char('u') => {
            let mut s = app.st.lock().unwrap();
            s.prompt = Some(Prompt::Likes);
            s.buf.clear();
        }
        KeyCode::Char('s') => {
            let mut s = app.st.lock().unwrap();
            s.prompt = Some(Prompt::Save);
            s.buf.clear();
        }
        KeyCode::Char('l') => {
            let mut s = app.st.lock().unwrap();
            s.prompt = Some(Prompt::Load);
            s.buf.clear();
        }
        KeyCode::Char('n') => {
            let (ctx, idx) = {
                let s = app.st.lock().unwrap();
                let ctx = if vi == 0 {
                    s.results.clone()
                } else {
                    s.queue.clone()
                };
                (ctx, s.sel[vi] as i64 + 1)
            };
            play_from(app, ctx, idx);
        }
        KeyCode::Char('p') => {
            let (ctx, idx) = {
                let s = app.st.lock().unwrap();
                let ctx = if vi == 0 {
                    s.results.clone()
                } else {
                    s.queue.clone()
                };
                (ctx, s.sel[vi] as i64 - 1)
            };
            play_from(app, ctx, idx);
        }
        KeyCode::Right => {
            app.mpv.lock().unwrap().cmd(&["seek", "5", "relative"], 1000);
        }
        KeyCode::Left => {
            app.mpv.lock().unwrap().cmd(&["seek", "-5", "relative"], 1000);
        }
        KeyCode::Char('+') | KeyCode::Char('=') => {
            app.mpv.lock().unwrap().cmd(&["add", "volume", "5"], 1000);
        }
        KeyCode::Char('-') => {
            app.mpv.lock().unwrap().cmd(&["add", "volume", "-5"], 1000);
        }
        KeyCode::Char('r') => {
            let pos = {
                let s = app.st.lock().unwrap();
                if s.playing.is_none() {
                    None
                } else {
                    Some(s.anchor_pos.max(0.0))
                }
            };
            if let Some(pos) = pos {
                app.status("переподключаю…");
                reload_stream(app, pos);
            }
        }
        _ => {}
    }
}

fn on_mouse(app: &Arc<App>, m: MouseEvent, height: u16, width: u16) {
    if !matches!(m.kind, MouseEventKind::Down(MouseButton::Left)) {
        return;
    }
    let bar_row = height.saturating_sub(3);
    if m.row != bar_row {
        return;
    }
    let dur = app
        .mpv
        .lock()
        .unwrap()
        .prop("duration")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    if dur <= 0.0 {
        return;
    }
    let barw = (width as i32 - 26).max(10) as f64;
    let frac = ((m.column as f64 - 2.0) / barw).clamp(0.0, 1.0);
    let pos = frac * dur;
    app.mpv
        .lock()
        .unwrap()
        .cmd(&["seek", &format!("{:.3}", pos), "absolute"], 1000);
}

// ─────────────────────── обложка в kitty ───────────────────────

fn delete_images(term: &mut Term) -> io::Result<()> {
    let out = term.backend_mut();
    out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\")?;
    out.flush()
}

fn transmit_image(term: &mut Term, id: i64, data: &[u8]) -> io::Result<()> {
    let b64 = B64.encode(data);
    let chunks: Vec<&[u8]> = b64.as_bytes().chunks(3000).collect();
    let out = term.backend_mut();
    for (i, chunk) in chunks.iter().enumerate() {
        let last = i + 1 == chunks.len();
        let m = if last { 0 } else { 1 };
        if i == 0 {
            write!(out, "\x1b_Ga=t,f=100,i={},q=2,m={};", id, m)?;
        } else {
            write!(out, "\x1b_Gm={},i={};", m, id)?;
        }
        out.write_all(chunk)?;
        out.write_all(b"\x1b\\")?;
    }
    out.flush()
}

fn place_image(term: &mut Term, id: i64, art: Rect) -> io::Result<()> {
    let out = term.backend_mut();
    write!(
        out,
        "\x1b7\x1b[{};{}H\x1b_Ga=p,i={},p=1,c={},r={},q=2\x1b\\\x1b8",
        art.y + 1,
        art.x + 1,
        id,
        art.width,
        art.height
    )?;
    out.flush()
}

fn draw_cover(term: &mut Term, app: &Arc<App>) -> io::Result<()> {
    let art = *app.art.lock().unwrap();
    let (id, path) = {
        let s = app.st.lock().unwrap();
        match (&s.playing, &s.cover) {
            (Some(t), Some(p)) if t.id != 0 => (t.id, Some(p.clone())),
            _ => (0, None),
        }
    };
    let mut cs = app.cover_ui.lock().unwrap();
    let Some(art) = art.filter(|_| id != 0 && path.is_some()) else {
        if cs.image_id != 0 {
            delete_images(term)?;
            cs.image_id = 0;
            cs.placement = None;
        }
        return Ok(());
    };
    let key = (art.x, art.y, art.width, art.height);
    if cs.image_id != id || (cs.placement.is_some() && cs.placement != Some(key)) {
        delete_images(term)?;
        cs.image_id = 0;
        cs.placement = None;
    }
    if cs.image_id != id {
        if let Some(p) = path {
            match fs::read(&p) {
                Ok(data) => {
                    transmit_image(term, id, &data)?;
                    cs.image_id = id;
                }
                Err(_) => return Ok(()),
            }
        }
    }
    if cs.placement != Some(key) {
        place_image(term, id, art)?;
        cs.placement = Some(key);
    }
    Ok(())
}

// ─────────────────────── запуск ───────────────────────

fn lock_single() -> Option<File> {
    use fs2::FileExt;
    let dir = cache_dir();
    let _ = fs::create_dir_all(&dir);
    let f = OpenOptions::new()
        .create(true)
        .write(true)
        .open(dir.join("ember-music.lock"))
        .ok()?;
    if f.try_lock_exclusive().is_ok() {
        Some(f)
    } else {
        None
    }
}

fn proxy_up() -> Option<String> {
    std::net::TcpStream::connect_timeout(
        &"127.0.0.1:9888".parse().ok()?,
        Duration::from_millis(300),
    )
    .ok()
    .map(|_| "http://127.0.0.1:9888".to_string())
}

fn probe(query: &str) -> i32 {
    let proxy = proxy_up();
    match search_tracks(proxy.as_deref(), query) {
        Ok(v) => {
            println!("найдено: {}", v.len());
            for t in v.iter().take(5) {
                println!("{} — {}", t.title, t.user);
            }
            0
        }
        Err(e) => {
            eprintln!("ошибка: {}", e);
            1
        }
    }
}

#[cfg(windows)]
fn ipc_connect_test(addr: &str) -> i32 {
    match ipc::Conn::connect(addr) {
        Ok(mut c) => {
            if c.send(b"{\"command\":[\"get_property\",\"mpv-version\"],\"request_id\":1}\n")
                .is_err()
            {
                eprintln!("write: ошибка");
                return 1;
            }
            match c.recv_line(Duration::from_secs(3)) {
                Ok(Some(line)) => {
                    println!("{}", line);
                    0
                }
                Ok(None) => {
                    eprintln!("read: таймаут");
                    1
                }
                Err(e) => {
                    eprintln!("read: {}", e);
                    1
                }
            }
        }
        Err(e) => {
            eprintln!("connect: {}", e);
            1
        }
    }
}

#[cfg(windows)]
fn setup_console() {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut c_void;
        fn SetConsoleOutputCP(cp: u32) -> i32;
        fn SetConsoleCP(cp: u32) -> i32;
        fn GetConsoleMode(h: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut c_void, mode: u32) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
    const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    unsafe {
        // без этого старый conhost показывает кириллицу как «кашу»
        let _ = SetConsoleOutputCP(65001);
        let _ = SetConsoleCP(65001);
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if GetConsoleMode(h, &mut mode) != 0 {
            let _ = SetConsoleMode(
                h,
                mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
            );
        }
    }
}

#[cfg(unix)]
fn maybe_reexec_in_kitty() -> bool {
    use std::io::IsTerminal;
    if env::var("EMBER_KITTY_REEXEC").is_ok() {
        return false;
    }
    let term = env::var("TERM").unwrap_or_default();
    let in_kitty = env::var("KITTY_WINDOW_ID").is_ok() || term.contains("kitty");
    let tty = std::io::stdout().is_terminal();
    // нормальный терминал — работаем как есть
    if in_kitty || (tty && !term.starts_with("xterm")) {
        return false;
    }
    // xterm с шрифтом без кириллицы или запуск вообще без терминала
    let kitty = env::var("EMBER_KITTY_BIN").unwrap_or_else(|_| "kitty".to_string());
    if Command::new(&kitty).arg("--version").output().is_err() {
        return false;
    }
    let Ok(exe) = env::current_exe() else {
        return false;
    };
    let mut cmd = Command::new(&kitty);
    cmd.arg("--class=music")
        .arg("-T")
        .arg("music")
        .arg("-e")
        .arg(exe);
    for a in env::args().skip(1) {
        cmd.arg(a);
    }
    cmd.env("EMBER_KITTY_REEXEC", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn().is_ok()
}

fn main() -> io::Result<()> {
    #[cfg(windows)]
    setup_console();
    let first = env::args().nth(1).unwrap_or_default();
    if first == "--version" {
        println!("ember-music {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if first == "--probe" {
        let q = env::args().nth(2).unwrap_or_else(|| "kira".into());
        std::process::exit(probe(&q));
    }
    if first == "--ipc-connect" {
        let addr = env::args().nth(2).unwrap_or_default();
        #[cfg(windows)]
        std::process::exit(ipc_connect_test(&addr));
        #[cfg(unix)]
        {
            let _ = addr;
            eprintln!("только для Windows-теста");
            std::process::exit(1);
        }
    }
    #[cfg(unix)]
    if !first.starts_with("--") && maybe_reexec_in_kitty() {
        return Ok(());
    }

    if first == "--ipc-test" {
        let proxy = proxy_up();
        let mut m = Mpv::new(proxy.as_deref());
        match m.prop("mpv-version") {
            Some(v) => {
                println!("mpv ipc ok: {}", v);
                m.quit();
                return Ok(());
            }
            None => {
                eprintln!("mpv ipc: нет ответа");
                m.quit();
                std::process::exit(1);
            }
        }
    }

    if lock_single().is_none() {
        println!("MUSIC уже запущен в другом окне");
        return Ok(());
    }

    let proxy = proxy_up();
    let queue: Vec<Track> = load_json(&cfg("queue.json"), Vec::new());
    let playlists: BTreeMap<String, Vec<Track>> =
        load_json(&cfg("playlists.json"), BTreeMap::new());
    let start_query = first;
    let view = if start_query.is_empty() && !queue.is_empty() {
        View::Queue
    } else {
        View::Results
    };

    let kitty = env::var("KITTY_WINDOW_ID").is_ok()
        || env::var("TERM")
            .map(|t| t.contains("kitty"))
            .unwrap_or(false);
    let app = Arc::new(App {
        st: Mutex::new(State {
            results: Vec::new(),
            queue,
            playlists,
            view,
            sel: [0, 0],
            off: [0, 0],
            query: String::new(),
            prompt: None,
            status: "нажми / чтобы искать".into(),
            buf: String::new(),
            now: String::new(),
            cover: None,
            cover_px: None,
            eq: Vec::new(),
            playing: None,
            playing_ctx: Vec::new(),
            playing_idx: -1,
            anchor_pos: f64::NAN,
            anchor_time: 0.0,
            reloading: false,
            reload_started: 0.0,
            blocked: false,
            has_playing: false,
        }),
        mpv: Mutex::new(Mpv::new(proxy.as_deref())),
        cava: Mutex::new(None),
        proxy,
        kitty,
        art: Mutex::new(None),
        cover_ui: Mutex::new(CoverUi {
            image_id: 0,
            placement: None,
        }),
    });

    #[cfg(unix)]
    start_eq(&app);

    if !start_query.is_empty() {
        {
            let mut s = app.st.lock().unwrap();
            s.query = start_query.clone();
        }
        do_search(&app, start_query);
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    write!(stdout, "\x1b[?1000h\x1b[?1002h\x1b[?1006h")?;
    stdout.flush()?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.hide_cursor()?;
    terminal.clear()?;

    let mut running = true;
    let mut pr = Value::Null;
    let mut pr_time = 0.0f64;
    let mut np_time = 0.0f64;

    while running {
        let now = now_secs();
        if pr_time == 0.0 || now - pr_time > 0.25 {
            pr = poll_mpv(&app);
            pr_time = now;
        }
        watchdog(&app, &pr);
        terminal.draw(|f| ui(f, &app, &pr))?;
        if app.kitty {
            draw_cover(&mut terminal, &app)?;
        }
        if now - np_time > 2.0 {
            let p = cache_dir().join("nowplaying.json");
            let _ = fs::write(&p, nowplaying_json(&app, &pr));
            np_time = now;
        }

        if event::poll(Duration::from_millis(250))? {
            match event::read()? {
                Event::Key(k) => on_key(&app, k, &mut running),
                Event::Mouse(m) => {
                    let size = terminal.size()?;
                    on_mouse(&app, m, size.height, size.width);
                }
                _ => {}
            }
        }
    }

    if app.kitty && app.cover_ui.lock().unwrap().image_id != 0 {
        delete_images(&mut terminal)?;
    }
    if let Some(mut c) = app.cava.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    let _ = fs::remove_file(cache_dir().join("nowplaying.json"));

    write!(
        terminal.backend_mut(),
        "\x1b[?1000l\x1b[?1002l\x1b[?1006l"
    )?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    disable_raw_mode()?;
    app.status("выход");
    Ok(())
}

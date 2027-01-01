#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod inject;

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_SUSPENDED: u32 = 0x0000_0004;
const LOG_LIMIT: usize = 1200;

const FLTOKEN: &str = "3db3ba5dcbd2e16703f3978d";
const CALDERA: &str = "eyJhbGciOiJFUzI1NiIsInR5cCI6IkpXVCJ9.eyJhY2NvdW50X2lkIjoiYmU5ZGE1YzJmYmVhNDQwN2IyZjQwZWJhYWQ4NTlhZDQiLCJnZW5lcmF0ZWQiOjE2Mzg3MTcyNzgsImNhbGRlcmFHdWlkIjoiMzgxMGI4NjMtMmE2NS00NDU3LTliNTgtNGRhYjNiNDgyYTg2IiwiYWNQcm92aWRlciI6IkVhc3lBbnRpQ2hlYXQiLCJub3RlcyI6IiIsImZhbGxiYWNrIjpmYWxzZX0.VAWQB67RTxhiWOxx7DBjnzDnXyyEnX7OljJm-j2d88G_WgwQ9wrE6lwMEHZHjBd1ISJdUO1UVUqkfLdU5nofBQ";

const DEFAULT_PLAYLIST: &str = "/Game/Athena/Playlists/Playlist_DefaultSolo.Playlist_DefaultSolo";
const DEFAULT_PLAYLIST_ID: &str = "playlist_defaultsolo";
const PLAYLIST_IDS: [&str; 8] = [
    "playlist_defaultsolo",
    "playlist_defaultduo",
    "playlist_trios",
    "playlist_defaultsquad",
    "playlist_showdownalt_solo",
    "playlist_showdownalt_duos",
    "playlist_showdownalt_trios",
    "playlist_showdownalt_squads",
];

fn normalize_playlist_id(input: &str) -> Result<String, String> {
    let v = input.trim().to_ascii_lowercase();
    if PLAYLIST_IDS.contains(&v.as_str()) {
        Ok(v)
    } else {
        Err(format!("unknown playlist id '{input}'"))
    }
}

fn backend_json_post(port: u16, path: &str, body: &str) -> Result<String, String> {
    use std::io::{Read, Write};
    let addr: std::net::SocketAddr = format!("127.0.0.1:{port}").parse().map_err(|e: std::net::AddrParseError| e.to_string())?;
    let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(1500))
        .map_err(|e| format!("connect 127.0.0.1:{port}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(5000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(3000)));
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let status = text.lines().next().unwrap_or("");
    if !(status.contains(" 200 ") || status.ends_with(" 200")) {
        return Err(format!("backend {path} failed: {} {}", status, text.chars().take(200).collect::<String>()));
    }
    Ok(text.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
}

const OPTIONAL_CLIENT_DLLS: [&str; 6] = [
    "ErbiumClient.dll",
    "SyndicateClient.dll",
    "SyndicatePadAssist.dll",
    "SyndicateConsoleRecovery.dll",
    "SyndicateMenu.dll",
    "console.dll",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    source_dir: String,
    runtime_dir: String,
    node_exe: String,
    port: u16,
    game_port: u16,
    users: Vec<String>,
    selected_user: String,
    game_dir: String,
    dlls_dir: String,
    playlist_id: String,
}

impl Default for Config {
    fn default() -> Self {
        let game_dir = default_game_dir();
        let dlls_dir = default_dlls_dir();
        Self {
            source_dir: default_source_dir(),
            runtime_dir: default_runtime_dir(),
            node_exe: String::new(),
            port: 3551,
            game_port: 7777,
            users: Vec::new(),
            selected_user: String::new(),
            game_dir,
            dlls_dir,
            playlist_id: DEFAULT_PLAYLIST_ID.to_string(),
        }
    }
}

struct AppState {
    config: Mutex<Config>,
    children: Mutex<Vec<(String, Child)>>,
    logs: Mutex<Vec<String>>,
}

#[derive(Serialize)]
struct StateView {
    source_dir: String,
    runtime_dir: String,
    config_path: String,
    source_ok: bool,
    runtime_ok: bool,
    deps_installed: bool,
    configured: bool,
    node_exe: String,
    port: u16,
    game_port: u16,
    users: Vec<String>,
    selected_user: String,
    playlist_id: String,
    game_dir: String,
    game_ok: bool,
    dlls_dir: String,
    dlls_ok: bool,
    dlls_missing: Vec<String>,
    backend_running: bool,
    host_running: bool,
    game_running: bool,
    session_running: bool,
    port_open: bool,
    ready: bool,
    logs: Vec<String>,
}

fn appdata_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| r"C:\Users\James\AppData\Roaming".into());
    PathBuf::from(appdata).join("Asteria")
}

fn logs_dir() -> PathBuf {
    appdata_dir().join("logs")
}

fn config_path() -> PathBuf {
    appdata_dir().join("config.json")
}

fn default_runtime_dir() -> String {
    appdata_dir().join("backend").display().to_string()
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default()
}

fn default_source_dir() -> String {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    let exe = exe_dir();
    if !exe.as_os_str().is_empty() {
        starts.push(exe);
    }
    for start in starts {
        let mut cur = start;
        for _ in 0..8 {
            let cand = cur.join("src").join("dlls").join("lawinserver");
            if cand.join("index.js").is_file() && cand.join("package.json").is_file() {
                return cand.display().to_string();
            }
            if !cur.pop() {
                break;
            }
        }
    }
    String::new()
}

fn game_exe_in(root: &Path) -> Option<PathBuf> {
    let exe = root
        .join("FortniteGame")
        .join("Binaries")
        .join("Win64")
        .join("FortniteClient-Win64-Shipping.exe");
    if exe.is_file() {
        Some(exe)
    } else {
        None
    }
}

fn find_game_root(dir: &Path, depth: u32) -> Option<PathBuf> {
    if game_exe_in(dir).is_some() {
        return Some(dir.to_path_buf());
    }
    if depth == 0 || !dir.is_dir() {
        return None;
    }
    for entry in fs::read_dir(dir).ok()?.flatten() {
        if entry.path().is_dir() {
            if let Some(found) = find_game_root(&entry.path(), depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn default_game_dir() -> String {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users\James".into());
    let games = PathBuf::from(home).join("Games");
    for name in ["Fortnite-24.30", "windows-24.30"] {
        if let Some(root) = find_game_root(&games.join(name), 3) {
            return root.display().to_string();
        }
    }
    String::new()
}

fn dlls_rank(dir: &Path) -> Option<usize> {
    if !dir.is_dir() {
        return None;
    }
    for required in ["Erbium.dll", "cobalt.dll"] {
        if !dir.join(required).is_file() {
            return None;
        }
    }
    Some(OPTIONAL_CLIENT_DLLS.iter().filter(|m| dir.join(m).is_file()).count())
}

fn default_dlls_dir() -> String {
    let mut starts = vec![exe_dir()];
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    candidates.push(appdata_dir().join("dlls"));
    for start in starts {
        let mut cur = start;
        for _ in 0..6 {
            candidates.push(cur.join("dlls"));
            candidates.push(cur.join("runtime").join("dlls"));
            candidates.push(cur.join("dev").join("dlls"));
            if !cur.pop() {
                break;
            }
        }
    }
    let mut best: Option<(PathBuf, usize)> = None;
    for c in candidates {
        if let Some(score) = dlls_rank(&c) {
            if best.as_ref().map(|(_, s)| score > *s).unwrap_or(true) {
                best = Some((c, score));
            }
        }
    }
    best.map(|(p, _)| p.display().to_string()).unwrap_or_default()
}

fn load_config() -> Config {
    let mut cfg: Config = fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if cfg.source_dir.trim().is_empty() || !Path::new(&cfg.source_dir).join("index.js").is_file() {
        let def = default_source_dir();
        if !def.is_empty() || cfg.source_dir.trim().is_empty() {
            cfg.source_dir = def;
        }
    }
    if cfg.runtime_dir.trim().is_empty() {
        cfg.runtime_dir = default_runtime_dir();
    }
    if cfg.port == 0 {
        cfg.port = 3551;
    }
    if cfg.game_port == 0 {
        cfg.game_port = 7777;
    }
    if cfg.game_dir.trim().is_empty() {
        cfg.game_dir = default_game_dir();
    }
    if cfg.dlls_dir.trim().is_empty() {
        cfg.dlls_dir = default_dlls_dir();
    }
    if normalize_playlist_id(&cfg.playlist_id).is_err() {
        cfg.playlist_id = DEFAULT_PLAYLIST_ID.to_string();
    }
    cfg
}

fn save_config(cfg: &Config) -> Result<(), String> {
    let path = config_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&path, serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

fn log_line(state: &AppState, msg: impl AsRef<str>) {
    let mut logs = state.logs.lock().unwrap();
    logs.push(msg.as_ref().to_string());
    if logs.len() > LOG_LIMIT {
        let drop = logs.len() - LOG_LIMIT;
        logs.drain(0..drop);
    }
}

fn tcp_port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok()
}

fn http_ok(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(400)) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let req = format!(
        "GET /fortnite/api/version HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut buf = [0u8; 256];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => {
            let s = String::from_utf8_lossy(&buf[..n]);
            s.starts_with("HTTP/1.1 200") || s.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

fn find_node_exe(cfg: &Config) -> PathBuf {
    let configured = cfg.node_exe.trim();
    if !configured.is_empty() && !configured.eq_ignore_ascii_case("node.exe") {
        let p = PathBuf::from(configured);
        if p.is_file() {
            return p;
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in ["node.exe", "node"] {
                let p = dir.join(name);
                if p.is_file() {
                    return p;
                }
            }
        }
    }
    for candidate in [
        r"C:\Program Files\nodejs\node.exe",
        r"C:\Program Files (x86)\nodejs\node.exe",
    ] {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from("node.exe")
}

/// Remove exited children and log their exit once.
fn prune_children(state: &AppState) {
    let mut exited: Vec<String> = Vec::new();
    {
        let mut guard = state.children.lock().unwrap();
        let old = std::mem::take(&mut *guard);
        let mut kept = Vec::with_capacity(old.len());
        for (name, mut child) in old {
            match child.try_wait() {
                Ok(Some(status)) => exited.push(format!("{name} exited ({status})")),
                Ok(None) => kept.push((name, child)),
                Err(_) => kept.push((name, child)),
            }
        }
        *guard = kept;
    }
    for msg in exited {
        log_line(state, msg);
    }
}

fn child_running(state: &AppState, name: &str) -> bool {
    state
        .children
        .lock()
        .unwrap()
        .iter()
        .any(|(n, _)| n == name)
}

fn kill_named(state: &AppState, name: &str) {
    let mut killed = 0;
    {
        let mut guard = state.children.lock().unwrap();
        let old = std::mem::take(&mut *guard);
        let mut kept = Vec::new();
        for (n, mut child) in old {
            if n == name {
                let _ = child.kill();
                let _ = child.wait();
                killed += 1;
            } else {
                kept.push((n, child));
            }
        }
        *guard = kept;
    }
    if killed > 0 {
        log_line(state, format!("stopped {name}"));
    }
}

fn kill_child_pid(state: &AppState, name: &str, pid: u32) {
    let mut killed = 0;
    {
        let mut guard = state.children.lock().unwrap();
        let old = std::mem::take(&mut *guard);
        let mut kept = Vec::new();
        for (n, mut child) in old {
            if n == name && child.id() == pid {
                let _ = child.kill();
                let _ = child.wait();
                killed += 1;
            } else {
                kept.push((n, child));
            }
        }
        *guard = kept;
    }
    if killed > 0 {
        log_line(state, format!("stopped {name} (pid {pid})"));
    }
}

fn stop_all_children(state: &AppState) {
    let old = {
        let mut guard = state.children.lock().unwrap();
        std::mem::take(&mut *guard)
    };
    for (name, mut child) in old.into_iter().rev() {
        let pid = child.id();
        let _ = child.kill();
        let _ = child.wait();
        log_line(state, format!("stopped {name} (pid {pid})"));
    }
}

fn build_state(state: &AppState) -> StateView {
    prune_children(state);
    let cfg = state.config.lock().unwrap().clone();
    let src = PathBuf::from(cfg.source_dir.trim());
    let rt = PathBuf::from(cfg.runtime_dir.trim());
    let source_ok = src.join("index.js").is_file() && src.join("package.json").is_file();
    let runtime_ok = rt.join("index.js").is_file() && rt.join("package.json").is_file();
    let deps_installed = rt.join("node_modules").join("express").is_dir();
    let configured = rt.join("Config").join("config.ini").is_file();
    let backend_running = child_running(state, "backend");
    let host_running = child_running(state, "host");
    let game_running = child_running(state, "game");
    let session_running = backend_running || host_running || game_running;
    let port_open = tcp_port_open(cfg.port);
    let ready = port_open && http_ok(cfg.port);
    let game_ok = !cfg.game_dir.trim().is_empty()
        && game_exe_in(Path::new(cfg.game_dir.trim())).is_some();
    let dll_dir = PathBuf::from(cfg.dlls_dir.trim());
    let mut dlls_missing = Vec::new();
    if cfg.dlls_dir.trim().is_empty() || !dll_dir.is_dir() {
        dlls_missing.push("dlls dir".to_string());
    } else {
        for m in ["Erbium.dll", "cobalt.dll"] {
            if !dll_dir.join(m).is_file() {
                dlls_missing.push(m.to_string());
            }
        }
    }
    let dlls_ok = dlls_missing.is_empty();
    let logs = state.logs.lock().unwrap().clone();
    let node_exe = find_node_exe(&cfg).display().to_string();
    StateView {
        source_dir: cfg.source_dir,
        runtime_dir: cfg.runtime_dir,
        config_path: config_path().display().to_string(),
        source_ok,
        runtime_ok,
        deps_installed,
        configured,
        node_exe,
        port: cfg.port,
        game_port: cfg.game_port,
        users: cfg.users,
        selected_user: cfg.selected_user,
        playlist_id: cfg.playlist_id,
        game_dir: cfg.game_dir,
        game_ok,
        dlls_dir: cfg.dlls_dir,
        dlls_ok,
        dlls_missing,
        backend_running,
        host_running,
        game_running,
        session_running,
        port_open,
        ready,
        logs,
    }
}

fn upsert_ini(text: &str, section: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    let mut cur: String;
    let mut in_section = false;
    let mut insert_at: Option<usize> = None;
    let mut found_section = false;

    for i in 0..lines.len() {
        let t = lines[i].trim().to_string();
        if t.starts_with('[') && t.ends_with(']') {
            if in_section && insert_at.is_none() {
                insert_at = Some(i);
            }
            cur = t[1..t.len() - 1].trim().to_string();
            in_section = cur.eq_ignore_ascii_case(section);
            if in_section {
                found_section = true;
                insert_at = None;
            }
            continue;
        }
        if in_section {
            if let Some((k, _)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    lines[i] = format!("{key}={value}");
                    return lines.join("\n") + "\n";
                }
            }
        }
    }

    if found_section {
        let at = insert_at.unwrap_or(lines.len());
        lines.insert(at, format!("{key}={value}"));
    } else {
        if !lines.is_empty() && !lines.last().map(|l| l.trim().is_empty()).unwrap_or(true) {
            lines.push(String::new());
        }
        lines.push(format!("[{section}]"));
        lines.push(format!("{key}={value}"));
    }
    lines.join("\n") + "\n"
}

fn apply_user_config(runtime: &Path, user: &str, game_port: u16) -> Result<(), String> {
    let ini = runtime.join("Config").join("config.ini");
    if !ini.is_file() {
        return Err(format!("backend config not found: {}", ini.display()));
    }
    let mut text = fs::read_to_string(&ini).map_err(|e| e.to_string())?;
    text = upsert_ini(&text, "Config", "bUseConfigDisplayName", "true");
    text = upsert_ini(&text, "Config", "displayName", user);
    text = upsert_ini(&text, "GameServer", "ip", "127.0.0.1");
    text = upsert_ini(&text, "GameServer", "port", &game_port.to_string());
    fs::write(&ini, text).map_err(|e| e.to_string())
}

fn is_code_path(rel: &Path) -> bool {
    rel == Path::new("index.js")
        || rel == Path::new("package.json")
        || rel == Path::new("package-lock.json")
        || rel.starts_with("src")
}

fn copy_backend_tree(src: &Path, dst: &Path) -> Result<usize, String> {
    fn walk(src: &Path, dst: &Path, rel: &Path, copied: &mut usize) -> Result<(), String> {
        fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
        let rd = fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
        for entry in rd.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.eq_ignore_ascii_case("node_modules") || name_str == ".git" {
                continue;
            }
            let from = entry.path();
            let to = dst.join(&name);
            let child_rel = rel.join(&name);
            if from.is_dir() {
                if child_rel == Path::new("profiles") && to.is_dir() {
                    continue;
                }
                walk(&from, &to, &child_rel, copied)?;
            } else if from.is_file() {
                let preserve = child_rel == Path::new("Config").join("config.ini");
                let overwrite = is_code_path(&child_rel);
                if (preserve || !overwrite) && to.exists() {
                    continue;
                }
                if overwrite && to.is_file() {
                    let same = match (fs::read(&from), fs::read(&to)) {
                        (Ok(a), Ok(b)) => a == b,
                        _ => false,
                    };
                    if same {
                        continue;
                    }
                }
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", from.display()))?;
                *copied += 1;
            }
        }
        Ok(())
    }
    let mut copied = 0;
    walk(src, dst, Path::new(""), &mut copied)?;
    Ok(copied)
}

fn npm_install(state: &AppState, cfg: &Config, runtime: &Path) -> Result<(), String> {
    let node = find_node_exe(cfg);
    let npm_cli = node
        .parent()
        .map(|d| d.join("node_modules").join("npm").join("bin").join("npm-cli.js"))
        .filter(|p| p.is_file());

    let mut cmd = if let Some(cli) = npm_cli {
        let mut c = Command::new(&node);
        c.arg(cli).arg("install").arg("--no-audit").arg("--no-fund");
        c
    } else {
        let mut c = Command::new("cmd.exe");
        c.args(["/C", "npm", "install", "--no-audit", "--no-fund"]);
        c
    };
    cmd.current_dir(runtime)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    cmd.env("NO_PROXY", "localhost,127.0.0.1,::1")
        .env("no_proxy", "localhost,127.0.0.1,::1")
        .env_remove("HTTP_PROXY")
        .env_remove("HTTPS_PROXY")
        .env_remove("ALL_PROXY");
    let output = cmd.output().map_err(|e| format!("failed to run npm: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    for line in stdout.lines().chain(stderr.lines()) {
        let t = line.trim();
        if !t.is_empty() {
            log_line(state, format!("[npm] {t}"));
        }
    }
    if !output.status.success() {
        return Err(format!("npm install failed ({})", output.status));
    }
    Ok(())
}

fn prepare_backend(state: &AppState, cfg: &Config, force_install: bool) -> Result<(), String> {
    let src = PathBuf::from(cfg.source_dir.trim());
    if !src.join("index.js").is_file() || !src.join("package.json").is_file() {
        return Err(format!(
            "backend source not found at {} (expected index.js and package.json)",
            src.display()
        ));
    }
    let rt = PathBuf::from(cfg.runtime_dir.trim());
    if rt.as_os_str().is_empty() {
        return Err("runtime directory is empty".into());
    }
    let copied = copy_backend_tree(&src, &rt)?;
    log_line(
        state,
        format!(
            "backend runtime synced to {} ({copied} files updated)",
            rt.display()
        ),
    );

    if !cfg.selected_user.trim().is_empty() {
        apply_user_config(&rt, cfg.selected_user.trim(), cfg.game_port)?;
        log_line(
            state,
            format!(
                "configured lawinserver for user '{}' (game server 127.0.0.1:{})",
                cfg.selected_user, cfg.game_port
            ),
        );
    } else {
        log_line(state, "no user selected yet; config.ini left unchanged");
    }

    let deps_installed = rt.join("node_modules").join("express").is_dir();
    if !deps_installed || force_install {
        log_line(state, "installing backend dependencies (npm install)...");
        npm_install(state, cfg, &rt)?;
        log_line(state, "backend dependencies installed");
    } else {
        log_line(state, "backend dependencies already installed");
    }
    Ok(())
}

fn apply_user_config_if_ready(state: &AppState, cfg: &Config) {
    if cfg.selected_user.trim().is_empty() {
        return;
    }
    let rt = PathBuf::from(cfg.runtime_dir.trim());
    if rt.join("Config").join("config.ini").is_file() {
        match apply_user_config(&rt, cfg.selected_user.trim(), cfg.game_port) {
            Ok(()) => log_line(
                state,
                format!("config.ini displayName set to '{}'", cfg.selected_user),
            ),
            Err(e) => log_line(state, format!("could not update config.ini: {e}")),
        }
    }
}

fn start_backend(app: &AppHandle, state: &AppState, cfg: &Config) -> Result<(), String> {
    prune_children(state);
    if child_running(state, "backend") {
        return Err("backend is already running".into());
    }
    if tcp_port_open(cfg.port) {
        return Err(format!(
            "port {} is already in use (another backend or service is listening)",
            cfg.port
        ));
    }
    let rt = PathBuf::from(cfg.runtime_dir.trim());
    if !rt.join("index.js").is_file() {
        return Err("backend runtime is not set up; run Setup first".into());
    }
    let node = find_node_exe(cfg);
    let mut cmd = Command::new(&node);
    cmd.arg("index.js")
        .current_dir(&rt)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    cmd.env("PORT", cfg.port.to_string())
        .env("NO_PROXY", "localhost,127.0.0.1,::1")
        .env("no_proxy", "localhost,127.0.0.1,::1")
        .env_remove("HTTP_PROXY")
        .env_remove("HTTPS_PROXY")
        .env_remove("ALL_PROXY")
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .env_remove("all_proxy");

    log_line(
        state,
        format!(
            "starting backend: {} index.js (cwd {})",
            node.display(),
            rt.display()
        ),
    );
    let mut child = cmd.spawn().map_err(|e| format!("failed to start node: {e}"))?;
    let pid = child.id();
    log_line(state, format!("backend started (pid {pid})"));

    if let Some(stdout) = child.stdout.take() {
        let app = app.clone();
        thread::spawn(move || {
            use std::io::BufRead;
            let reader = std::io::BufReader::new(stdout);
            for line in reader.lines().flatten() {
                let state = app.state::<AppState>();
                log_line(&state, format!("[backend] {line}"));
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app = app.clone();
        thread::spawn(move || {
            use std::io::BufRead;
            let reader = std::io::BufReader::new(stderr);
            for line in reader.lines().flatten() {
                let state = app.state::<AppState>();
                log_line(&state, format!("[backend:err] {line}"));
            }
        });
    }

    state.children.lock().unwrap().push(("backend".into(), child));

    let deadline = Instant::now() + Duration::from_secs(25);
    while Instant::now() < deadline {
        prune_children(state);
        if !child_running(state, "backend") {
            return Err("backend exited before it was ready (see log)".into());
        }
        if tcp_port_open(cfg.port) && http_ok(cfg.port) {
            log_line(
                state,
                format!(
                    "backend ready on http://127.0.0.1:{} (XMPP/matchmaker ws://127.0.0.1:80)",
                    cfg.port
                ),
            );
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
    kill_named(state, "backend");
    Err(format!(
        "backend did not start listening on port {} within 25s",
        cfg.port
    ))
}

fn random_hex(len: usize) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut out = format!("{nanos:032x}");
    while out.len() < len {
        out.push_str(&format!("{:08x}", std::process::id()));
    }
    out.truncate(len);
    out
}

fn spawn_child(
    state: &AppState,
    app: &AppHandle,
    name: &str,
    cmd: &mut Command,
    suspended: bool,
    log_path: Option<&Path>,
) -> Result<u32, String> {
    let out_path = log_path
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| logs_dir().join(format!("{name}-stdout.log")));
    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let (out, err) = match fs::File::create(&out_path) {
        Ok(a) => match a.try_clone() {
            Ok(b) => (Stdio::from(a), Stdio::from(b)),
            Err(_) => (Stdio::from(a), Stdio::null()),
        },
        Err(_) => (Stdio::null(), Stdio::null()),
    };
    cmd.creation_flags(CREATE_NO_WINDOW | if suspended { CREATE_SUSPENDED } else { 0 })
        .env_remove("HTTP_PROXY")
        .env_remove("HTTPS_PROXY")
        .env_remove("ALL_PROXY")
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .env_remove("all_proxy")
        .stdout(out)
        .stderr(err)
        .stdin(Stdio::null());
    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to start {name}: {e}"))?;
    let pid = child.id();
    log_line(app.state::<AppState>().inner(), format!("started {name} (pid {pid})"));
    state.children.lock().unwrap().push((name.to_string(), child));
    Ok(pid)
}

fn read_log_text(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else {
        return String::new();
    };
    let len = meta.len();
    const HEAD: u64 = 512 * 1024;
    const TAIL: u64 = 4 * 1024 * 1024;
    if len <= HEAD + TAIL {
        return fs::read(path)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
    }
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else {
        return String::new();
    };
    let mut head = vec![0u8; HEAD as usize];
    let n = f.read(&mut head).unwrap_or(0);
    let mut tail = vec![0u8; TAIL as usize];
    let _ = f.seek(SeekFrom::Start(len - TAIL));
    let m = f.read(&mut tail).unwrap_or(0);
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&head[..n]),
        String::from_utf8_lossy(&tail[..m])
    )
}

fn find_log(requested: &Path, started_unix: u64, marker: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("FortniteGame").join("Saved").join("Logs");
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("FortniteGame") && name.ends_with(".log") && !name.contains("-backup-") {
                    candidates.push(e.path());
                }
            }
        }
    }
    candidates.push(requested.to_path_buf());
    for c in candidates {
        let Ok(meta) = fs::metadata(&c) else { continue };
        if meta.len() == 0 {
            continue;
        }
        let Ok(mtime) = meta.modified() else { continue };
        let m = mtime.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        if m + 2 < started_unix {
            continue;
        }
        let text = read_log_text(&c);
        if text.contains(marker) {
            return Some(c);
        }
    }
    None
}

fn frame_of(line: &str) -> Option<u32> {
    let a = line.find("][")?;
    let rest = &line[a + 2..];
    let b = rest.find(']')?;
    rest[..b].trim().parse().ok()
}

fn normalize_game_dir(input: &str) -> Result<PathBuf, String> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err("game directory is empty".into());
    }
    let p = PathBuf::from(raw);
    let mut cur = Some(p.as_path());
    while let Some(c) = cur {
        if game_exe_in(c).is_some() {
            return Ok(c.to_path_buf());
        }
        cur = c.parent();
    }
    Err(format!(
        "no FortniteGame/Binaries/Win64/FortniteClient-Win64-Shipping.exe found at or above {raw}"
    ))
}

fn resolve_game_exe(cfg: &Config) -> Result<PathBuf, String> {
    if cfg.game_dir.trim().is_empty() {
        return Err("game directory not set; set the 24.30 build folder in the Paths section".into());
    }
    game_exe_in(Path::new(cfg.game_dir.trim()))
        .ok_or_else(|| format!("game exe not found under {}", cfg.game_dir))
}

fn resolve_dlls_dir(cfg: &Config) -> Result<PathBuf, String> {
    let dir = PathBuf::from(cfg.dlls_dir.trim());
    if cfg.dlls_dir.trim().is_empty() || !dir.is_dir() {
        return Err("dlls directory not set or missing; set it in the Paths section".into());
    }
    let missing: Vec<&str> = ["Erbium.dll", "cobalt.dll"]
        .into_iter()
        .filter(|m| !dir.join(m).is_file())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "missing required DLL(s) in {}: {}",
            dir.display(),
            missing.join(", ")
        ));
    }
    Ok(dir)
}

#[cfg(windows)]
fn mute_host_audio(app: AppHandle, pid: u32, client_pid: Option<u32>) {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let state = app.state::<AppState>();
    let enumerator: IMMDeviceEnumerator =
        match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
            Ok(e) => e,
            Err(e) => {
                log_line(&state, format!("host: audio mute unavailable: {e}"));
                unsafe { CoUninitialize() };
                return;
            }
        };
    let mut logged = false;
    let mut error_logged = false;
    let mut host_muted = false;
    let mut client_cleared = false;
    while inject::process_alive(pid) {
        let result: windows::core::Result<(bool, bool)> = (|| unsafe {
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            let count = sessions.GetCount()?;
            let mut muted_host = false;
            let mut saw_client = false;
            for i in 0..count {
                let control = sessions.GetSession(i)?;
                let control2: IAudioSessionControl2 = control.cast()?;
                let session_pid = control2.GetProcessId().unwrap_or(0);
                if session_pid == pid {
                    let volume: ISimpleAudioVolume = control.cast()?;
                    volume.SetMute(true, std::ptr::null())?;
                    muted_host = true;
                } else if Some(session_pid) == client_pid {
                    saw_client = true;
                }
            }
            Ok((muted_host, saw_client))
        })();
        match result {
            Ok((muted_host, saw_client)) => {
                if muted_host {
                    host_muted = true;
                }
                // The playable client process shares the Fortnite executable path with the
                // headless host; on Windows its new audio session can inherit the host's mute.
                // Clear that once the host is muted, so only the host session stays silent.
                if host_muted && saw_client && !client_cleared {
                    let clear: windows::core::Result<()> = (|| unsafe {
                        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
                        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                        let sessions = manager.GetSessionEnumerator()?;
                        let count = sessions.GetCount()?;
                        for i in 0..count {
                            let control = sessions.GetSession(i)?;
                            let control2: IAudioSessionControl2 = control.cast()?;
                            if Some(control2.GetProcessId().unwrap_or(0)) == client_pid {
                                let volume: ISimpleAudioVolume = control.cast()?;
                                volume.SetMute(false, std::ptr::null())?;
                            }
                        }
                        Ok(())
                    })();
                    match clear {
                        Ok(()) => {
                            client_cleared = true;
                            let cpid = client_pid.unwrap_or(0);
                            log_line(&state, format!("host: cleared client audio mute (pid {cpid})"));
                        }
                        Err(e) => {
                            if !error_logged {
                                log_line(&state, format!("host: client unmute failed: {e}"));
                                error_logged = true;
                            }
                        }
                    }
                }
                if muted_host && !logged {
                    log_line(&state, "host: muted host audio session");
                    logged = true;
                }
            }
            Err(e) => {
                if !error_logged {
                    log_line(&state, format!("host: audio mute failed: {e}"));
                    error_logged = true;
                }
            }
        }
        thread::sleep(Duration::from_millis(400));
    }
    unsafe { CoUninitialize() };
}

#[cfg(not(windows))]
fn mute_host_audio(_app: AppHandle, _pid: u32, _client_pid: Option<u32>) {}

fn epic_common_args() -> [String; 4] {
    [
        "-epicapp=Fortnite".to_string(),
        "-epicenv=Prod".into(),
        "-epiclocale=en-us".into(),
        "-epicportal".into(),
    ]
}

fn eac_args() -> [String; 4] {
    [
        "-nobe".to_string(),
        "-fromfl=eac".into(),
        format!("-fltoken={FLTOKEN}"),
        format!("-caldera={CALDERA}"),
    ]
}

fn read_restart_request(path: &Path) -> Option<(u32, String)> {
    let text = fs::read_to_string(path).ok()?;
    let mut parts = text.split_whitespace();
    let pid = parts.next()?.parse::<u32>().ok()?;
    let reason = parts.next().unwrap_or("unknown").to_string();
    Some((pid, reason))
}

fn read_playlist_request(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let value = text.trim();
    if value.len() < 8 || value.len() > 512 || !value.starts_with("/Game/") {
        return None;
    }
    if value.contains(['\r', '\n', '\0']) {
        return None;
    }
    Some(value.to_string())
}

/// Start (or restart) the headless Erbium host and attach its startup pipeline.
/// Returns the new host pid.
#[allow(clippy::too_many_arguments)]
fn start_host(
    app: &AppHandle,
    state: &AppState,
    cfg: &Config,
    game_exe: &Path,
    dlls: &Path,
    log_dir: &Path,
    server_dir: &Path,
    users_dir: &Path,
    sequence: u32,
    playlist: &str,
) -> Result<u32, String> {
    let _ = fs::remove_file(server_dir.join("ready.pid"));
    let _ = fs::remove_file(server_dir.join("restart.request"));
    let _ = fs::remove_file(server_dir.join("restart.request.tmp"));
    let _ = fs::remove_file(server_dir.join("playlist.active"));
    let _ = fs::remove_file(server_dir.join("occupancy.json"));

    let run_id = random_hex(32);
    let host_log = log_dir.join(if sequence <= 1 {
        "host.log".to_string()
    } else {
        format!("host-{sequence}.log")
    });
    let host_stdout = log_dir.join(if sequence <= 1 {
        "host-stdout.log".to_string()
    } else {
        format!("host-stdout-{sequence}.log")
    });
    let mut host = Command::new(game_exe);
    host.args(epic_common_args())
        .args([
            "-nullrhi",
            "-nosound",
            "-nosplash",
            "-NoMovie",
            "-FORCELOGFLUSH",
            "-nothreadtimeout",
            "-NoHangDetection",
            "-ini:Engine:[Core.System]:HangDuration=0",
            "-LogCmds=LogAbilitySystem off, LogGameStats off, LogFortCustomization off, LogSkeletalMesh off, LogLevelActorContainer off",
        ])
        .args(eac_args())
        .args([
            "-AUTH_TYPE=exchangecode",
            "-AUTH_LOGIN=unused",
            "-AUTH_PASSWORD=local",
            "-SyndicateDifficulty=medium",
            "-SyndicateBotsMin=99",
            "-SyndicateBotsMax=99",
        ])
        .arg(format!("-abslog={}", host_log.display()))
        .arg(format!("-AsteriaHostRun={run_id}"))
        .arg(format!("-SyndicateServerRun={run_id}"))
        .arg(format!("-UserDir={}", users_dir.display()))
        .env("TILTED_PLAYLIST", playlist)
        .env("TILTED_BOT_COUNT", "99")
        .env("TILTED_BOT_SKILL", "medium")
        .env("TILTED_SERVER_READY_FILE", server_dir.join("ready.pid"))
        .env("TILTED_SERVER_LOG", server_dir.join("stdout.log"))
        .env("TILTED_TICK_RATE", "30")
        .env("TILTED_SERVER_PORT", cfg.game_port.to_string())
        .env("SYNDICATE_SERVER_RUNTIME", &cfg.runtime_dir)
        .env("SYNDICATE_LOCKER_DIR", server_dir.join("locker"));
    let host_started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let host_pid = spawn_child(state, app, "host", &mut host, true, Some(&host_stdout))?;
    inject::hide_windows_thread(host_pid, false);
    log_line(state, "host: loading cobalt.dll");
    if let Err(e) = inject::inject_suspended(
        host_pid,
        &dlls.join("cobalt.dll"),
        Duration::from_secs(30),
        &|m| log_line(app.state::<AppState>().inner(), format!("host: {m}")),
    ) {
        kill_child_pid(state, "host", host_pid);
        return Err(format!("host cobalt.dll: {e}"));
    }
    if !inject::resume_process(host_pid) {
        kill_child_pid(state, "host", host_pid);
        return Err("host resume failed".into());
    }
    let client_pid = state
        .children
        .lock()
        .unwrap()
        .iter()
        .find(|(name, _)| name == "game")
        .map(|(_, child)| child.id());
    let mute_app = app.clone();
    thread::spawn(move || mute_host_audio(mute_app, host_pid, client_pid));

    let host_app = app.clone();
    let host_dlls = dlls.to_path_buf();
    let host_cfg = cfg.clone();
    let host_log_clone = host_log.clone();
    let host_marker = format!("-AsteriaHostRun={run_id}");
    let host_log_dir = log_dir.to_path_buf();
    let active_file = server_dir.join("playlist.active");
    let active_playlist = playlist.to_string();
    thread::spawn(move || {
        host_pipeline(
            host_app,
            host_pid,
            host_started,
            host_log_clone,
            host_marker,
            host_dlls,
            host_cfg,
            host_log_dir,
            active_file,
            active_playlist,
        );
    });
    Ok(host_pid)
}

fn host_restart_watcher(
    app: AppHandle,
    cfg: Config,
    game_exe: PathBuf,
    dlls: PathBuf,
    log_dir: PathBuf,
) {
    let state = app.state::<AppState>();
    let server_dir = PathBuf::from(&cfg.runtime_dir).join("Server");
    let users_dir = PathBuf::from(&cfg.runtime_dir).join("UserData");
    let request_path = server_dir.join("restart.request");
    let playlist_request_path = server_dir.join("playlist.request");
    let active_path = server_dir.join("playlist.active");
    let occupancy_path = server_dir.join("occupancy.json");
    let ready_path = server_dir.join("ready.pid");
    let mut current_pid: Option<u32> = None;
    let mut current_playlist: Option<String> = None;
    let mut sequence = 0u32;
    loop {
        thread::sleep(Duration::from_millis(500));
        if !child_running(&state, "game") || !child_running(&state, "backend") {
            break;
        }
        let host_alive = current_pid.map(inject::process_alive).unwrap_or(false);
        if current_pid.is_some() && !host_alive {
            log_line(&state, "host: process exited; waiting for next match request");
            current_pid = None;
        }
        if playlist_request_path.is_file() {
            let requested = read_playlist_request(&playlist_request_path);
            let _ = fs::remove_file(&playlist_request_path);
            if let Some(playlist) = requested {
                let needs_start = current_pid.is_none()
                    || current_playlist.as_deref() != Some(playlist.as_str());
                if needs_start {
                    if let Some(old_pid) = current_pid {
                        log_line(&state, format!("host: switching playlist to {playlist}"));
                        let _ = fs::remove_file(&active_path);
                        let _ = fs::remove_file(&occupancy_path);
                        let _ = fs::remove_file(&ready_path);
                        kill_child_pid(&state, "host", old_pid);
                        current_pid = None;
                    } else {
                        log_line(&state, format!("host: starting for playlist {playlist}"));
                    }
                    if !child_running(&state, "game") || !child_running(&state, "backend") {
                        break;
                    }
                    sequence += 1;
                    match start_host(
                        &app,
                        &state,
                        &cfg,
                        &game_exe,
                        &dlls,
                        &log_dir,
                        &server_dir,
                        &users_dir,
                        sequence,
                        &playlist,
                    ) {
                        Ok(new_pid) => {
                            current_pid = Some(new_pid);
                            current_playlist = Some(playlist);
                            log_line(&state, format!("host: started for playlist (pid {new_pid})"));
                        }
                        Err(e) => {
                            log_line(&state, format!("host: start failed: {e}"));
                        }
                    }
                    continue;
                }
            }
        }
        let Some(pid) = current_pid else {
            continue;
        };
        let Some((requested_pid, reason)) = read_restart_request(&request_path) else {
            continue;
        };
        if requested_pid != pid {
            if !inject::process_alive(requested_pid) {
                let _ = fs::remove_file(&request_path);
            }
            continue;
        }
        let _ = fs::remove_file(&request_path);
        let playlist = current_playlist.clone().unwrap_or_else(|| DEFAULT_PLAYLIST.to_string());
        log_line(&state, format!("host: restart requested after {reason}; recycling host"));
        let _ = fs::remove_file(&active_path);
        let _ = fs::remove_file(&occupancy_path);
        let _ = fs::remove_file(&ready_path);
        kill_child_pid(&state, "host", pid);
        current_pid = None;
        if !child_running(&state, "game") || !child_running(&state, "backend") {
            break;
        }
        sequence += 1;
        match start_host(
            &app,
            &state,
            &cfg,
            &game_exe,
            &dlls,
            &log_dir,
            &server_dir,
            &users_dir,
            sequence,
            &playlist,
        ) {
            Ok(new_pid) => {
                current_pid = Some(new_pid);
                log_line(&state, format!("host: recycled (pid {new_pid})"));
            }
            Err(e) => {
                log_line(&state, format!("host: recycle failed: {e}"));
            }
        }
    }
}

fn launch_session(
    app: &AppHandle,
    state: &AppState,
    cfg: &Config,
    game_exe: &Path,
    dlls: &Path,
) -> Result<(), String> {
    let stamp = format!(
        "{}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
        random_hex(8)
    );
    let log_dir = logs_dir().join(&stamp);
    fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    let client_log = log_dir.join("client.log");
    let server_dir = PathBuf::from(&cfg.runtime_dir).join("Server");
    let users_dir = PathBuf::from(&cfg.runtime_dir).join("UserData");
    let _ = fs::create_dir_all(&server_dir);
    let _ = fs::create_dir_all(&users_dir);
    let _ = fs::remove_file(server_dir.join("ready.pid"));
    let _ = fs::remove_file(server_dir.join("restart.request"));
    let _ = fs::remove_file(server_dir.join("playlist.active"));
    let _ = fs::remove_file(server_dir.join("occupancy.json"));

    let common = epic_common_args();
    let eac = eac_args();

    // Stub Epic launcher/EAC companion processes, kept suspended (frozen) like the
    // reference launcher does so the client does not exit its AppES check.
    if let Some(bin_dir) = game_exe.parent() {
        for (name, file) in [
            ("launcher-stub", "FortniteLauncher.exe"),
            ("eac-stub", "FortniteClient-Win64-Shipping_EAC.exe"),
        ] {
            let stub = bin_dir.join(file);
            if stub.exists() {
                let mut cmd = Command::new(&stub);
                cmd.args(&eac);
                if let Err(e) = spawn_child(
                    state,
                    app,
                    name,
                    &mut cmd,
                    true,
                    Some(&log_dir.join(format!("{name}.log"))),
                ) {
                    log_line(state, format!("game: {name} failed: {e}"));
                }
            } else {
                log_line(state, format!("game: {file} not found; skipping companion stub"));
            }
        }
    }

    // Player client with Cobalt injected while still suspended.
    let code = "local";
    let mut client = Command::new(game_exe);
    client
        .args(&common)
        .args([
            "-game",
            "-AUTH_TYPE=exchangecode",
            "-AUTH_LOGIN=unused",
            &format!("-AUTH_PASSWORD={code}"),
            "-skippatchcheck",
            "-USEALLAVAILABLECORES",
            "-nosplash",
        ])
        .args(&eac)
        .arg(format!("-abslog={}", client_log.display()))
        .arg(format!("-UserDir={}", users_dir.display()));
    let client_started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let client_pid = spawn_child(
        state,
        app,
        "game",
        &mut client,
        true,
        Some(&log_dir.join("game-stdout.log")),
    )?;

    log_line(state, "game: loading cobalt.dll");
    if let Err(e) = inject::inject_suspended(
        client_pid,
        &dlls.join("cobalt.dll"),
        Duration::from_secs(30),
        &|m| log_line(app.state::<AppState>().inner(), format!("game: {m}")),
    ) {
        stop_all_children(state);
        return Err(format!("game cobalt.dll: {e}"));
    }
    if !inject::resume_process(client_pid) {
        stop_all_children(state);
        return Err("game resume failed".into());
    }
    inject::hide_windows_thread(client_pid, true);

    let client_app = app.clone();
    let client_dlls = dlls.to_path_buf();
    let client_cfg = cfg.clone();
    let client_log_clone = client_log.clone();
    let client_log_dir = log_dir.clone();
    thread::spawn(move || {
        client_pipeline(
            client_app,
            client_pid,
            client_started,
            client_log_clone,
            client_dlls,
            client_cfg,
            client_log_dir,
        );
    });

    log_line(state, "game: session launched");
    let watcher_app = app.clone();
    let watcher_cfg = cfg.clone();
    let watcher_exe = game_exe.to_path_buf();
    let watcher_dlls = dlls.to_path_buf();
    let watcher_log_dir = log_dir.clone();
    thread::spawn(move || {
        host_restart_watcher(
            watcher_app,
            watcher_cfg,
            watcher_exe,
            watcher_dlls,
            watcher_log_dir,
        );
    });

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn host_pipeline(
    app: AppHandle,
    host_pid: u32,
    started_unix: u64,
    requested_log: PathBuf,
    marker: String,
    dlls: PathBuf,
    cfg: Config,
    log_dir: PathBuf,
    active_file: PathBuf,
    active_playlist: String,
) {
    let state = app.state::<AppState>();
    const FRONTEND: &str = "Bringing World /Game/Maps/Frontend.Frontend up for play";
    let start = Instant::now();
    let mut host_log: Option<PathBuf> = None;
    let mut frontend_seen = false;
    while start.elapsed() < Duration::from_secs(300) {
        if !inject::process_alive(host_pid) {
            log_line(&state, "host: exited before frontend loaded");
            kill_child_pid(&state, "host", host_pid);
            return;
        }
        if host_log.is_none() {
            host_log = find_log(&requested_log, started_unix, &marker);
        }
        if let Some(p) = &host_log {
            if read_log_text(p).contains(FRONTEND) {
                frontend_seen = true;
                break;
            }
        } else if start.elapsed() > Duration::from_secs(60) {
            log_line(&state, "host: log not readable after 60s; loading Erbium on the timer");
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }

    if frontend_seen {
        log_line(&state, "host: frontend loaded");
        let settle = Instant::now();
        let mut last_streaming = usize::MAX;
        let mut quiet_since = Instant::now();
        loop {
            if !inject::process_alive(host_pid) {
                log_line(&state, "host: exited while settling before Erbium");
                kill_child_pid(&state, "host", host_pid);
                return;
            }
            let text = host_log.as_ref().map(|p| read_log_text(p)).unwrap_or_default();
            let from = text.rfind(FRONTEND).unwrap_or(0);
            let after = &text[from..];
            let streaming = after.matches("LogStreaming").count()
                + after.matches("ActivateLevel ").count()
                + after.matches("LogLevel:").count();
            if streaming != last_streaming {
                last_streaming = streaming;
                quiet_since = Instant::now();
            }
            let ticking = after.lines().any(|l| frame_of(l).map(|n| n > 0).unwrap_or(false));
            if (quiet_since.elapsed() >= Duration::from_secs(3) || settle.elapsed() >= Duration::from_secs(45))
                && ticking
            {
                log_line(
                    &state,
                    format!("host: lobby settled after {:.1}s", settle.elapsed().as_secs_f64()),
                );
                break;
            }
            if settle.elapsed() >= Duration::from_secs(120) {
                log_line(&state, "host: still busy after 120s; loading Erbium anyway");
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
    } else {
        log_line(&state, "host: frontend marker not seen; loading Erbium anyway");
        thread::sleep(Duration::from_millis(2000));
    }

    log_line(&state, "host: loading Erbium.dll");
    if let Err(e) = inject::inject(
        host_pid,
        &dlls.join("Erbium.dll"),
        Duration::from_secs(30),
        &|m| log_line(&state, format!("host: {m}")),
    ) {
        log_line(&state, format!("host Erbium.dll failed: {e}"));
        kill_child_pid(&state, "host", host_pid);
        return;
    }
    log_line(&state, "host: Erbium loaded; waiting for game port");

    let ready_file = PathBuf::from(&cfg.runtime_dir).join("Server").join("ready.pid");
    let island = Instant::now();
    let mut host_log_path = host_log;
    loop {
        if !inject::process_alive(host_pid) {
            log_line(&state, "host: exited while loading the island");
            kill_child_pid(&state, "host", host_pid);
            return;
        }
        if host_log_path.is_none() {
            host_log_path = find_log(&requested_log, started_unix, &marker);
        }
        let ready_by_file = fs::read_to_string(&ready_file)
            .ok()
            .map(|t| t.trim() == host_pid.to_string())
            .unwrap_or(false);
        let ready_in_log = host_log_path
            .as_ref()
            .map(|p| {
                let text = read_log_text(p);
                text.contains(&format!("listening on port {}", cfg.game_port))
                    || text.contains("Asteria_Terrain")
            })
            .unwrap_or(false);
        if tcp_port_open(cfg.game_port) || ready_by_file || ready_in_log {
            let _ = fs::write(&active_file, format!("{host_pid} {active_playlist}\n"));
            log_line(
                &state,
                format!(
                    "host: ready on 127.0.0.1:{} after {:.1}s",
                    cfg.game_port,
                    island.elapsed().as_secs_f64()
                ),
            );
            log_line(&state, format!("logs: {}", log_dir.display()));
            return;
        }
        if island.elapsed() > Duration::from_secs(300) {
            log_line(&state, "host: did not open the game port within 300s");
            kill_child_pid(&state, "host", host_pid);
            return;
        }
        thread::sleep(Duration::from_millis(500));
    }
}

fn client_pipeline(
    app: AppHandle,
    client_pid: u32,
    started_unix: u64,
    requested_log: PathBuf,
    dlls: PathBuf,
    _cfg: Config,
    log_dir: PathBuf,
) {
    let state = app.state::<AppState>();
    let start = Instant::now();
    let mut log_path: Option<PathBuf> = None;
    let mut ready = false;
    while start.elapsed() < Duration::from_secs(150) {
        if !inject::process_alive(client_pid) {
            log_line(&state, "game: exited during startup");
            if !state.children.lock().unwrap().is_empty() {
                stop_all_children(&state);
            }
            return;
        }
        if log_path.is_none() {
            log_path = find_log(&requested_log, started_unix, " -game ");
        }
        if let Some(p) = &log_path {
            let text = read_log_text(p);
            if text.contains("(Engine Initialization) Total time:")
                && text
                    .split('\n')
                    .any(|l| l.contains("[UOnlineAccountCommon::ContinueLoggingIn]") && l.contains("(Completed)"))
            {
                ready = true;
                break;
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    if ready {
        log_line(&state, "game: local login complete");
    } else {
        log_line(&state, "game: login wait timed out; loading late DLLs anyway");
    }

    for module in OPTIONAL_CLIENT_DLLS {
        let path = dlls.join(module);
        if path.is_file() && inject::process_alive(client_pid) {
            log_line(&state, format!("game: loading {module}"));
            if let Err(e) = inject::inject(
                client_pid,
                &path,
                Duration::from_secs(30),
                &|m| log_line(&state, format!("game: {m}")),
            ) {
                log_line(&state, format!("game: {module} failed: {e}"));
            }
        }
    }
    log_line(&state, format!("logs: {}", log_dir.display()));

    while inject::process_alive(client_pid) {
        thread::sleep(Duration::from_millis(500));
    }
    let still_have_children = !state.children.lock().unwrap().is_empty();
    if still_have_children {
        log_line(&state, "game: closed; stopping all services");
        stop_all_children(&state);
    }
}

fn validate_username(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.len() < 3 || trimmed.len() > 24 {
        return Err("username must be 3-24 characters".into());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ')
    {
        return Err("username can only use letters, numbers, spaces, _ and -".into());
    }
    Ok(trimmed.to_string())
}

#[tauri::command]
fn get_state(app: AppHandle) -> StateView {
    let state = app.state::<AppState>();
    build_state(&state)
}

#[tauri::command]
fn set_source_dir(app: AppHandle, path: String) -> Result<StateView, String> {
    let state = app.state::<AppState>();
    let trimmed = path.trim().to_string();
    let p = PathBuf::from(&trimmed);
    if !p.join("index.js").is_file() || !p.join("package.json").is_file() {
        return Err(format!(
            "{} is not a LawinServer backend (missing index.js or package.json)",
            p.display()
        ));
    }
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.source_dir = trimmed.clone();
        save_config(&cfg)?;
    }
    log_line(&state, format!("backend source set to {trimmed}"));
    Ok(build_state(&state))
}

#[tauri::command]
fn set_game_dir(app: AppHandle, path: String) -> Result<StateView, String> {
    let state = app.state::<AppState>();
    let root = normalize_game_dir(&path)?;
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.game_dir = root.display().to_string();
        save_config(&cfg)?;
    }
    log_line(&state, format!("game dir set to {}", root.display()));
    Ok(build_state(&state))
}

#[tauri::command]
fn set_dlls_dir(app: AppHandle, path: String) -> Result<StateView, String> {
    let state = app.state::<AppState>();
    let trimmed = path.trim().to_string();
    let p = PathBuf::from(&trimmed);
    if !p.is_dir() {
        return Err(format!("{} is not a directory", p.display()));
    }
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.dlls_dir = trimmed.clone();
        save_config(&cfg)?;
    }
    log_line(&state, format!("dlls dir set to {trimmed}"));
    Ok(build_state(&state))
}

#[tauri::command]
fn create_user(app: AppHandle, name: String) -> Result<StateView, String> {
    let name = validate_username(&name)?;
    let state = app.state::<AppState>();
    let cfg = {
        let mut cfg = state.config.lock().unwrap();
        if let Some(existing) = cfg.users.iter().find(|u| u.eq_ignore_ascii_case(&name)).cloned() {
            cfg.selected_user = existing;
        } else {
            cfg.users.push(name.clone());
            cfg.selected_user = name.clone();
        }
        save_config(&cfg)?;
        cfg.clone()
    };
    log_line(&state, format!("selected user '{}'", cfg.selected_user));
    apply_user_config_if_ready(&state, &cfg);
    Ok(build_state(&state))
}

#[tauri::command]
fn select_user(app: AppHandle, name: String) -> Result<StateView, String> {
    let state = app.state::<AppState>();
    let cfg = {
        let mut cfg = state.config.lock().unwrap();
        let existing = cfg
            .users
            .iter()
            .find(|u| u.eq_ignore_ascii_case(name.trim()))
            .cloned()
            .ok_or_else(|| format!("unknown user '{}'", name))?;
        cfg.selected_user = existing;
        save_config(&cfg)?;
        cfg.clone()
    };
    log_line(&state, format!("selected user '{}'", cfg.selected_user));
    apply_user_config_if_ready(&state, &cfg);
    Ok(build_state(&state))
}

#[tauri::command]
fn delete_user(app: AppHandle, name: String) -> Result<StateView, String> {
    let state = app.state::<AppState>();
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.users.retain(|u| !u.eq_ignore_ascii_case(name.trim()));
        if cfg.selected_user.eq_ignore_ascii_case(name.trim()) {
            cfg.selected_user = cfg.users.first().cloned().unwrap_or_default();
        }
        save_config(&cfg)?;
    }
    log_line(&state, format!("removed user '{}'", name.trim()));
    Ok(build_state(&state))
}

#[tauri::command]
async fn setup_backend(app: AppHandle, force: bool) -> Result<StateView, String> {
    let app2 = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        prepare_backend(&state, &cfg, force)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?;
    if let Err(e) = res {
        let state = app.state::<AppState>();
        log_line(&state, format!("setup failed: {e}"));
        return Err(e);
    }
    Ok(build_state(&app.state::<AppState>()))
}

#[tauri::command]
async fn set_playlist(app: AppHandle, playlist_id: String) -> Result<StateView, String> {
    let id = normalize_playlist_id(&playlist_id)?;
    let state = app.state::<AppState>();
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.playlist_id = id.clone();
        save_config(&cfg)?;
    }
    log_line(&state, format!("playlist selected: {id}"));
    let cfg = state.config.lock().unwrap().clone();
    if child_running(&state, "backend") && tcp_port_open(cfg.port) {
        let body = serde_json::json!({ "playlistId": id }).to_string();
        match backend_json_post(cfg.port, "/asteria/match/select", &body) {
            Ok(_) => log_line(&state, format!("match: backend selection updated to {id}")),
            Err(e) => log_line(&state, format!("match: backend selection update failed: {e}")),
        }
    }
    Ok(build_state(&app.state::<AppState>()))
}

#[tauri::command]
async fn play(app: AppHandle) -> Result<StateView, String> {
    let app2 = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        if cfg.selected_user.trim().is_empty() {
            return Err("create or select a user first".to_string());
        }
        prune_children(&state);
        if !state.children.lock().unwrap().is_empty() {
            return Err("a session is already running; press Stop first".to_string());
        }
        let game_exe = resolve_game_exe(&cfg)?;
        let dlls = resolve_dlls_dir(&cfg)?;
        prepare_backend(&state, &cfg, false)?;
        if tcp_port_open(cfg.port) {
            return Err(format!(
                "port {} is already in use; stop the other backend first",
                cfg.port
            ));
        }
        start_backend(&app2, &state, &cfg)?;
        let playlist_id = normalize_playlist_id(&cfg.playlist_id)?;
        log_line(&state, format!("match: requesting host for {playlist_id}"));
        let body = serde_json::json!({ "playlistId": playlist_id }).to_string();
        let _ = fs::remove_file(PathBuf::from(&cfg.runtime_dir).join("Server").join("playlist.request"));
        if let Err(e) = backend_json_post(cfg.port, "/asteria/match/start", &body) {
            stop_all_children(&state);
            return Err(e);
        }
        log_line(&state, format!("match: backend accepted {playlist_id}; host will start headless"));
        launch_session(&app2, &state, &cfg, &game_exe, &dlls)?;
        Ok(())
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?;
    if let Err(e) = res {
        let state = app.state::<AppState>();
        log_line(&state, format!("play failed: {e}"));
        return Err(e);
    }
    Ok(build_state(&app.state::<AppState>()))
}

#[tauri::command]
async fn stop(app: AppHandle) -> Result<StateView, String> {
    let app2 = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        log_line(&state, "stopping all services...");
        stop_all_children(&state);
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?;
    let _ = res;
    Ok(build_state(&app.state::<AppState>()))
}

fn terminate_children(state: &AppState) {
    let old = {
        let mut guard = state.children.lock().unwrap();
        std::mem::take(&mut *guard)
    };
    for (_, mut child) in old {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_request_parses_pid_and_reason() {
        let p = std::env::temp_dir().join(format!("asteria-restart-{}.txt", std::process::id()));
        fs::write(&p, "12345 win\n").unwrap();
        assert_eq!(read_restart_request(&p), Some((12345, "win".to_string())));
        fs::write(&p, "not a pid").unwrap();
        assert_eq!(read_restart_request(&p), None);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn playlist_request_accepts_only_game_paths() {
        let p = std::env::temp_dir().join(format!("asteria-playlist-{}.txt", std::process::id()));
        fs::write(&p, " /Game/Athena/Playlists/Playlist_DefaultDuo.Playlist_DefaultDuo\n").unwrap();
        assert_eq!(
            read_playlist_request(&p).as_deref(),
            Some("/Game/Athena/Playlists/Playlist_DefaultDuo.Playlist_DefaultDuo")
        );
        fs::write(&p, "C:/Windows/System32/cmd.exe").unwrap();
        assert_eq!(read_playlist_request(&p), None);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn ini_updates_existing_and_missing_keys() {
        let input = "[Config]\nbUseConfigDisplayName=false\ndisplayName=LawinServer\n\n[GameServer]\nip=127.0.0.1\nport=7777\n";
        let out = upsert_ini(input, "Config", "bUseConfigDisplayName", "true");
        let out = upsert_ini(&out, "Config", "displayName", "James");
        let out = upsert_ini(&out, "GameServer", "port", "7777");
        assert!(out.contains("bUseConfigDisplayName=true"));
        assert!(out.contains("displayName=James"));
        let out = upsert_ini(&out, "Extra", "key", "value");
        assert!(out.contains("[Extra]\nkey=value"));
    }
}

fn main() {
    let state = AppState {
        config: Mutex::new(load_config()),
        children: Mutex::new(Vec::new()),
        logs: Mutex::new(Vec::new()),
    };
    let app = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_source_dir,
            set_game_dir,
            set_dlls_dir,
            create_user,
            select_user,
            delete_user,
            setup_backend,
            set_playlist,
            play,
            stop
        ])
        .build(tauri::generate_context!())
        .expect("error while building Asteria");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = handle.state::<AppState>();
            terminate_children(&state);
        }
    });
}

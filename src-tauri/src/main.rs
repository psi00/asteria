#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const LOG_LIMIT: usize = 1000;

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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            source_dir: default_source_dir(),
            runtime_dir: default_runtime_dir(),
            node_exe: String::new(),
            port: 3551,
            game_port: 7777,
            users: Vec::new(),
            selected_user: String::new(),
        }
    }
}

struct AppState {
    config: Mutex<Config>,
    child: Mutex<Option<Child>>,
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
    running: bool,
    port_open: bool,
    ready: bool,
    logs: Vec<String>,
}

fn appdata_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| r"C:\Users\James\AppData\Roaming".into());
    PathBuf::from(appdata).join("Asteria")
}

fn config_path() -> PathBuf {
    appdata_dir().join("config.json")
}

fn default_runtime_dir() -> String {
    appdata_dir().join("backend").display().to_string()
}

fn default_source_dir() -> String {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            starts.push(dir.to_path_buf());
        }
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

fn poll_child(state: &AppState) -> bool {
    let mut guard = state.child.lock().unwrap();
    let mut exited: Option<String> = None;
    if let Some(child) = guard.as_mut() {
        match child.try_wait() {
            Ok(Some(status)) => {
                exited = Some(format!("backend exited ({status})"));
            }
            Ok(None) => return true,
            Err(e) => {
                exited = Some(format!("backend status error: {e}"));
            }
        }
    }
    if let Some(msg) = exited {
        *guard = None;
        drop(guard);
        log_line(state, msg);
    }
    false
}

fn build_state(state: &AppState) -> StateView {
    poll_child(state);
    let cfg = state.config.lock().unwrap().clone();
    let src = PathBuf::from(cfg.source_dir.trim());
    let rt = PathBuf::from(cfg.runtime_dir.trim());
    let source_ok = src.join("index.js").is_file() && src.join("package.json").is_file();
    let runtime_ok = rt.join("index.js").is_file() && rt.join("package.json").is_file();
    let deps_installed = rt.join("node_modules").join("express").is_dir();
    let configured = rt.join("Config").join("config.ini").is_file();
    let running = state.child.lock().unwrap().is_some();
    let port_open = tcp_port_open(cfg.port);
    let ready = port_open && http_ok(cfg.port);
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
        running,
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
    if poll_child(state) {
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

    *state.child.lock().unwrap() = Some(child);

    let deadline = Instant::now() + Duration::from_secs(25);
    while Instant::now() < deadline {
        if !poll_child(state) {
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
    let _ = stop_backend(state);
    Err(format!(
        "backend did not start listening on port {} within 25s",
        cfg.port
    ))
}

fn stop_backend(state: &AppState) -> Result<(), String> {
    let child = state.child.lock().unwrap().take();
    if let Some(mut child) = child {
        let pid = child.id();
        match child.kill() {
            Ok(()) => {
                let _ = child.wait();
                log_line(state, format!("backend stopped (pid {pid})"));
            }
            Err(e) => {
                log_line(state, format!("failed to stop backend pid {pid}: {e}"));
                return Err(format!("failed to stop backend: {e}"));
            }
        }
    } else {
        log_line(state, "backend is not running");
    }
    Ok(())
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
async fn play(app: AppHandle) -> Result<StateView, String> {
    let app2 = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();
        if cfg.selected_user.trim().is_empty() {
            return Err("create or select a user first".to_string());
        }
        prepare_backend(&state, &cfg, false)?;
        start_backend(&app2, &state, &cfg)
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
        stop_backend(&state)
    })
    .await
    .map_err(|e| format!("task failed: {e}"))?;
    if let Err(e) = res {
        let state = app.state::<AppState>();
        log_line(&state, format!("stop failed: {e}"));
        return Err(e);
    }
    Ok(build_state(&app.state::<AppState>()))
}

fn terminate_child(state: &AppState) {
    if let Some(mut child) = state.child.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        child: Mutex::new(None),
        logs: Mutex::new(Vec::new()),
    };
    let app = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_source_dir,
            create_user,
            select_user,
            delete_user,
            setup_backend,
            play,
            stop
        ])
        .build(tauri::generate_context!())
        .expect("error while building Asteria");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = handle.state::<AppState>();
            terminate_child(&state);
        }
    });
}

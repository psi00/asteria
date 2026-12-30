const invoke = window.__TAURI__.core.invoke;

const el = (id) => document.getElementById(id);
const sourceDir = el("sourceDir");
const gameDir = el("gameDir");
const dllsDir = el("dllsDir");
const forceInstall = el("forceInstall");
const backendStatus = el("backendStatus");
const gameStatus = el("gameStatus");
const dllStatus = el("dllStatus");
const runtimeDir = el("runtimeDir");
const userName = el("userName");
const userList = el("userList");
const selectedUser = el("selectedUser");
const playStatus = el("playStatus");
const playlistSel = el("playlistSel");
const errorBox = el("error");
const logBox = el("log");

const touched = { sourceDir: false, gameDir: false, dllsDir: false };
let state = null;
let busy = false;
let lastLogCount = -1;

function setBusy(value, label) {
  busy = value;
  for (const id of [
    "saveSource",
    "saveGame",
    "saveDlls",
    "setupBtn",
    "createUser",
    "playlistSel",
    "playBtn",
    "stopBtn",
  ]) {
    el(id).disabled = value;
  }
  if (label) playStatus.textContent = label;
}

function showError(msg) {
  errorBox.textContent = msg ? String(msg) : "";
}

async function call(fn, args, busyLabel) {
  showError("");
  setBusy(true, busyLabel);
  try {
    const next = await invoke(fn, args);
    if (next && next.users) render(next);
  } catch (e) {
    showError(e);
  } finally {
    setBusy(false);
    refresh();
  }
}

function render(s) {
  state = s;
  if (!touched.sourceDir || document.activeElement !== sourceDir) {
    sourceDir.value = s.source_dir || "";
  }
  if (!touched.gameDir || document.activeElement !== gameDir) {
    gameDir.value = s.game_dir || "";
  }
  if (!touched.dllsDir || document.activeElement !== dllsDir) {
    dllsDir.value = s.dlls_dir || "";
  }
  runtimeDir.textContent = s.runtime_dir || "(none)";

  gameStatus.textContent = s.game_ok
    ? "game exe: ok"
    : "game exe: missing (set the folder containing FortniteGame and Engine)";

  const missing = s.dlls_missing && s.dlls_missing.length ? ` — missing: ${s.dlls_missing.join(", ")}` : "";
  dllStatus.textContent = s.dlls_ok
    ? "required DLLs: ok (Erbium.dll, cobalt.dll; optional client DLLs auto-loaded if present)"
    : `required DLLs: missing${missing}`;

  backendStatus.textContent =
    `source: ${s.source_ok ? "ok" : "missing"} | runtime: ${s.runtime_ok ? "ok" : "not set up"}` +
    ` | deps: ${s.deps_installed ? "installed" : "missing"} | config: ${s.configured ? "present" : "missing"}\n` +
    `node: ${s.node_exe} | HTTP port: ${s.port} | game port: ${s.game_port}`;

  selectedUser.textContent = s.selected_user || "none";
  if (s.playlist_id && playlistSel.value !== s.playlist_id) {
    playlistSel.value = s.playlist_id;
  }

  userList.innerHTML = "";
  for (const name of s.users) {
    const li = document.createElement("li");
    if (name === s.selected_user) li.className = "selected";
    const span = document.createElement("span");
    span.className = "name";
    span.textContent = name;
    li.appendChild(span);

    const selectBtn = document.createElement("button");
    selectBtn.textContent = name === s.selected_user ? "selected" : "select";
    selectBtn.disabled = busy || name === s.selected_user;
    selectBtn.onclick = () => call("select_user", { name }, `selecting ${name}...`);
    li.appendChild(selectBtn);

    const delBtn = document.createElement("button");
    delBtn.textContent = "delete";
    delBtn.disabled = busy;
    delBtn.onclick = () => call("delete_user", { name }, `deleting ${name}...`);
    li.appendChild(delBtn);

    userList.appendChild(li);
  }

  const parts = [
    `backend: ${s.backend_running ? (s.ready ? "ready" : "starting") : "stopped"}`,
    `host: ${s.host_running ? "running" : "stopped"}`,
    `game: ${s.game_running ? "running" : "stopped"}`,
  ].join(" | ");
  if (s.session_running) {
    playStatus.textContent = parts;
  } else if (s.port_open) {
    playStatus.textContent = `${parts} | port ${s.port} is in use by another process`;
  } else {
    playStatus.textContent = parts;
  }

  el("playlistSel").disabled = busy;
  el("playBtn").disabled = busy || s.session_running;
  el("stopBtn").disabled = busy || !s.session_running;

  if (s.logs.length !== lastLogCount) {
    lastLogCount = s.logs.length;
    const atBottom = logBox.scrollTop + logBox.clientHeight >= logBox.scrollHeight - 20;
    logBox.textContent = s.logs.join("\n");
    if (atBottom) logBox.scrollTop = logBox.scrollHeight;
  }
}

async function refresh() {
  try {
    const s = await invoke("get_state");
    render(s);
  } catch (e) {
    showError(e);
  }
}

el("saveSource").onclick = () => {
  touched.sourceDir = false;
  call("set_source_dir", { path: sourceDir.value }, "saving backend path...");
};
sourceDir.addEventListener("input", () => {
  touched.sourceDir = true;
});

el("saveGame").onclick = () => {
  touched.gameDir = false;
  call("set_game_dir", { path: gameDir.value }, "saving game path...");
};
gameDir.addEventListener("input", () => {
  touched.gameDir = true;
});

el("saveDlls").onclick = () => {
  touched.dllsDir = false;
  call("set_dlls_dir", { path: dllsDir.value }, "saving dlls path...");
};
dllsDir.addEventListener("input", () => {
  touched.dllsDir = true;
});

el("setupBtn").onclick = () =>
  call("setup_backend", { force: forceInstall.checked }, "setting up backend (this can take a while)...");

el("createUser").onclick = () => {
  const name = userName.value.trim();
  if (!name) {
    showError("enter a username");
    return;
  }
  call("create_user", { name }, `creating user ${name}...`).then(() => {
    if (!errorBox.textContent) userName.value = "";
  });
};

userName.addEventListener("keydown", (e) => {
  if (e.key === "Enter") el("createUser").click();
});

playlistSel.onchange = () =>
  call("set_playlist", { playlistId: playlistSel.value }, `selecting ${playlistSel.options[playlistSel.selectedIndex].text}...`);
el("playBtn").onclick = () => call("play", {}, "starting backend, host and game for selected mode...");
el("stopBtn").onclick = () => call("stop", {}, "stopping all services...");

refresh();
setInterval(() => {
  if (!busy) refresh();
}, 900);

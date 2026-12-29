const invoke = window.__TAURI__.core.invoke;

const el = (id) => document.getElementById(id);
const sourceDir = el("sourceDir");
const forceInstall = el("forceInstall");
const backendStatus = el("backendStatus");
const runtimeDir = el("runtimeDir");
const userName = el("userName");
const userList = el("userList");
const selectedUser = el("selectedUser");
const playStatus = el("playStatus");
const errorBox = el("error");
const logBox = el("log");

let state = null;
let busy = false;
let sourceTouched = false;
let lastLogCount = -1;

function setBusy(value, label) {
  busy = value;
  for (const id of ["saveSource", "setupBtn", "createUser", "playBtn", "stopBtn"]) {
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
  if (!sourceTouched || document.activeElement !== sourceDir) {
    sourceDir.value = s.source_dir || "";
  }
  runtimeDir.textContent = s.runtime_dir || "(none)";
  backendStatus.textContent =
    `source: ${s.source_ok ? "ok" : "missing"} | runtime: ${s.runtime_ok ? "ok" : "not set up"}` +
    ` | deps: ${s.deps_installed ? "installed" : "missing"} | config: ${s.configured ? "present" : "missing"}\n` +
    `node: ${s.node_exe} | HTTP port: ${s.port} | game port: ${s.game_port}`;

  selectedUser.textContent = s.selected_user || "none";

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

  if (s.running && s.ready) {
    playStatus.textContent = `backend running and ready on http://127.0.0.1:${s.port}`;
  } else if (s.running) {
    playStatus.textContent = `backend starting (port ${s.port})...`;
  } else if (s.port_open) {
    playStatus.textContent = `backend not started by launcher; port ${s.port} is in use`;
  } else {
    playStatus.textContent = "backend stopped";
  }

  el("playBtn").disabled = busy || s.running;
  el("stopBtn").disabled = busy || !s.running;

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
  sourceTouched = false;
  call("set_source_dir", { path: sourceDir.value }, "saving backend path...");
};
sourceDir.addEventListener("input", () => {
  sourceTouched = true;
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

el("playBtn").onclick = () => call("play", {}, "starting backend...");
el("stopBtn").onclick = () => call("stop", {}, "stopping backend...");

refresh();
setInterval(() => {
  if (!busy) refresh();
}, 900);

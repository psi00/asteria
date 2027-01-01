const functions = require("../utils/functions");
const net = require("net");
const fs = require("fs");
const path = require("path");
const ini = require("ini");
const { execFileSync } = require("child_process");
const playlists = require("../utils/playlists");

function hostConfig() {
  try {
    const cfg = ini.parse(fs.readFileSync(path.join(__dirname, "..", "..", "Config", "config.ini"), "utf8"));
    const ip = (cfg.GameServer && cfg.GameServer.ip) || "127.0.0.1";
    const port = Number((cfg.GameServer && cfg.GameServer.port) || 7777);
    return { ip, port };
  } catch {
    return { ip: "127.0.0.1", port: 7777 };
  }
}

function hostListening(ip, port, hostPid) {
  // The Unreal host listens on UDP (not TCP) for the game port. Check the UDP socket
  // and prefer the PID recorded in playlist.active so a different process on the same
  // port cannot satisfy the wait.
  if (process.platform === "win32") {
    try {
      const out = execFileSync("netstat", ["-ano", "-p", "udp"], {
        encoding: "utf8",
        windowsHide: true,
      });
      return out.split(/\r?\n/).some((line) => {
        const parts = line.trim().split(/\s+/);
        if (parts.length < 4 || parts[0].toUpperCase() !== "UDP") return false;
        const local = parts[1];
        if (!local.endsWith(":" + port)) return false;
        if (hostPid && parts[parts.length - 1] !== String(hostPid)) return false;
        return true;
      });
    } catch {
      return false;
    }
  }
  return new Promise((resolve) => {
    const sock = net.connect({ host: ip, port });
    let settled = false;
    const done = (ok) => {
      if (settled) return;
      settled = true;
      sock.destroy();
      resolve(ok);
    };
    sock.setTimeout(500, () => done(false));
    sock.once("connect", () => done(true));
    sock.once("error", () => done(false));
  });
}

function hostReadyPid(playlistPath) {
  const serverDir = path.join(__dirname, "..", "..", "Server");
  let active = "";
  try {
    active = fs.readFileSync(path.join(serverDir, "playlist.active"), "utf8").trim();
  } catch {
    return false;
  }
  const activeParts = active.split(/\s+/);
  if (activeParts.length < 2 || activeParts.slice(1).join(" ") !== playlistPath) return false;
  let occupancy = null;
  try {
    occupancy = JSON.parse(fs.readFileSync(path.join(serverDir, "occupancy.json"), "utf8"));
  } catch {
    // A fresh host has not published occupancy yet (only done while a human is connected).
    return activeParts[0];
  }
  if (!occupancy) return false;
  if (String(occupancy.Pid) !== activeParts[0] || occupancy.Accepting !== true || occupancy.Ended === true) return false;
  return activeParts[0];
}

function hostReadyFor(playlistPath) {
  return Boolean(hostReadyPid(playlistPath));
}

async function waitForHost() {
  const { ip, port } = hostConfig();
  for (let i = 0; i < 360; i++) {
    const wanted = playlists.getCurrent().path;
    const pid = hostReadyPid(wanted);
    if (pid && (await hostListening(ip, port, pid))) return true;
    // Stay silent while queued: sending another "Waiting" status after "Queued" makes
    // the client raise ServiceProtocolError and abort matchmaking.
    await functions.sleep(500);
  }
  return false;
}

module.exports = async (ws) => {
  // create hashes
  const ticketId = functions.MakeID().replace(/-/gi, "");
  const matchId = functions.MakeID().replace(/-/gi, "");
  const sessionId = functions.MakeID().replace(/-/gi, "");

  Connecting();
  await functions.sleep(800);
  Waiting();
  await functions.sleep(1000);
  Queued();
  await functions.sleep(4000);
  if (!(await waitForHost())) {
    try {
      ws.close();
    } catch {}
    return;
  }
  SessionAssignment();
  await functions.sleep(2000);
  Join();

  function Connecting() {
    ws.send(
      JSON.stringify({
        payload: {
          state: "Connecting",
        },
        name: "StatusUpdate",
      })
    );
  }

  function Waiting() {
    ws.send(
      JSON.stringify({
        payload: {
          totalPlayers: 1,
          connectedPlayers: 1,
          state: "Waiting",
        },
        name: "StatusUpdate",
      })
    );
  }

  function Queued() {
    ws.send(
      JSON.stringify({
        payload: {
          ticketId: ticketId,
          queuedPlayers: 0,
          estimatedWaitSec: 0,
          status: {},
          state: "Queued",
        },
        name: "StatusUpdate",
      })
    );
  }

  function SessionAssignment() {
    ws.send(
      JSON.stringify({
        payload: {
          matchId: matchId,
          state: "SessionAssignment",
        },
        name: "StatusUpdate",
      })
    );
  }

  function Join() {
    ws.send(
      JSON.stringify({
        payload: {
          matchId: matchId,
          sessionId: sessionId,
          joinDelaySec: 1,
        },
        name: "Play",
      })
    );
  }
};

const functions = require("../utils/functions");
const net = require("net");
const fs = require("fs");
const path = require("path");
const ini = require("ini");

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

function hostListening(ip, port) {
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

async function waitForHost(ws) {
  const { ip, port } = hostConfig();
  let waiting = false;
  for (let i = 0; i < 240; i++) {
    if (await hostListening(ip, port)) return true;
    if (!waiting) {
      waiting = true;
      try {
        ws.send(JSON.stringify({
          payload: { totalPlayers: 1, connectedPlayers: 1, state: "Waiting" },
          name: "StatusUpdate",
        }));
      } catch {}
    }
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
  if (!(await waitForHost(ws))) {
    try {
      ws.send(JSON.stringify({
        payload: { state: "Waiting", totalPlayers: 1, connectedPlayers: 1 },
        name: "StatusUpdate",
      }));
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

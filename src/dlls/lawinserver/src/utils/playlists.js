const fs = require("fs");
const path = require("path");

const serverDir = path.join(__dirname, "..", "..", "Server");

const known = {
  playlist_defaultsolo: {
    token: "playlist_defaultsolo",
    name: "Playlist_DefaultSolo",
    path: "/Game/Athena/Playlists/Playlist_DefaultSolo.Playlist_DefaultSolo",
  },
  playlist_defaultduo: {
    token: "playlist_defaultduo",
    name: "Playlist_DefaultDuo",
    path: "/Game/Athena/Playlists/Playlist_DefaultDuo.Playlist_DefaultDuo",
  },
  playlist_trios: {
    token: "playlist_trios",
    name: "Playlist_Trios",
    path: "/Game/Athena/Playlists/Playlist_Trios.Playlist_Trios",
  },
  playlist_defaultsquad: {
    token: "playlist_defaultsquad",
    name: "Playlist_DefaultSquad",
    path: "/Game/Athena/Playlists/Playlist_DefaultSquad.Playlist_DefaultSquad",
  },
  playlist_showdownalt_solo: {
    token: "playlist_showdownalt_solo",
    name: "Playlist_ShowdownAlt_Solo",
    path: "/Game/Athena/Playlists/Showdown/Playlist_ShowdownAlt_Solo.Playlist_ShowdownAlt_Solo",
  },
  playlist_showdownalt_duos: {
    token: "playlist_showdownalt_duos",
    name: "Playlist_ShowdownAlt_Duos",
    path: "/Game/Athena/Playlists/Showdown/Playlist_ShowdownAlt_Duos.Playlist_ShowdownAlt_Duos",
  },
  playlist_showdownalt_trios: {
    token: "playlist_showdownalt_trios",
    name: "Playlist_ShowdownAlt_Trios",
    path: "/Game/Athena/Playlists/Showdown/Playlist_ShowdownAlt_Trios.Playlist_ShowdownAlt_Trios",
  },
  playlist_showdownalt_squads: {
    token: "playlist_showdownalt_squads",
    name: "Playlist_ShowdownAlt_Squads",
    path: "/Game/Athena/Playlists/Showdown/Playlist_ShowdownAlt_Squads.Playlist_ShowdownAlt_Squads",
  },
};

const defaultPlaylist = known.playlist_defaultsolo;
let current = defaultPlaylist;

function normalizeToken(raw) {
  let value = String(raw || "").trim();
  if (!value) return "playlist_defaultsolo";
  try {
    value = decodeURIComponent(value);
  } catch {}
  if (value.includes(":")) value = value.slice(value.lastIndexOf(":") + 1);
  value = value.trim().toLowerCase();
  if (value.startsWith("playlist_")) return value;
  if (value === "solo" || value === "defaultsolo") return "playlist_defaultsolo";
  if (value === "duo" || value === "duos" || value === "defaultduo") return "playlist_defaultduo";
  if (value === "trio" || value === "trios") return "playlist_trios";
  if (value === "squad" || value === "squads" || value === "defaultsquad") return "playlist_defaultsquad";
  return value;
}

function deriveName(token) {
  return token
    .split("_")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join("_");
}

function resolve(raw) {
  const token = normalizeToken(raw);
  if (known[token]) return known[token];
  const name = deriveName(token);
  return {
    token,
    name,
    path: `/Game/Athena/Playlists/${name}.${name}`,
  };
}

function requestPath() {
  return path.join(serverDir, "playlist.request");
}

function writeRequest(playlist) {
  try {
    fs.mkdirSync(serverDir, { recursive: true });
    const dest = requestPath();
    const tmp = dest + ".tmp";
    fs.writeFileSync(tmp, playlist.path + "\n");
    try {
      fs.renameSync(tmp, dest);
    } catch {
      try {
        fs.unlinkSync(dest);
      } catch {}
      fs.renameSync(tmp, dest);
    }
    return true;
  } catch (err) {
    console.log("failed to write playlist.request:", err.message);
    return false;
  }
}

function setFromBucket(bucketId) {
  const playlist = resolve(bucketId);
  current = playlist;
  writeRequest(playlist);
  return playlist;
}

function getCurrent() {
  return current;
}

module.exports = { resolve, setFromBucket, getCurrent, requestPath };

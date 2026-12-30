const Express = require("express");
const express = Express.Router();
const playlists = require("../utils/playlists");

function requestedPlaylist(req) {
  const body = req.body || {};
  return body.playlistId || body.playlist || body.gamemodeId || req.query.playlistId || req.query.playlist;
}

express.post("/asteria/match/start", async (req, res) => {
  const playlist = playlists.selectFromLauncher(requestedPlaylist(req), true);
  res.json({
    ok: true,
    playlistId: playlist.token,
    playlistName: playlist.name,
    playlistPath: playlist.path,
  });
});

express.post("/asteria/match/select", async (req, res) => {
  const playlist = playlists.selectFromLauncher(requestedPlaylist(req), false);
  res.json({
    ok: true,
    playlistId: playlist.token,
    playlistName: playlist.name,
    playlistPath: playlist.path,
  });
});

module.exports = express;

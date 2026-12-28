# Asteria — Feature & Requirements List

**Definition:** Asteria is a customisable offline season based on Fortnite build **24.30**
(Chapter 4 Season 2, "MEGA"). Windows x64 launcher + local backend + local game server,
single-player against bots using a legally obtained 24.30 client.

Status tags: `[v1.0]` initial release · `[update]` post-1.0 feature update · `[future]` long-term ·
`[?]` needs investigation/decision · `[x]` checked/answered

---

## 0. Non-negotiables

- **Offline by default** — launch, login, queue, play, reward and save work with no network
  connection and no external requests. Loopback only.
- **No dead toggles** — a setting ships only if it actually changes behaviour on 24.30.
- **Season-locked** — single season/build (24.30). No build selector, no multi-season catalog.
- **User supplies the game** — for now the user must already have 24.30 installed; the
  launcher locates/picks the build directory. Asteria does not redistribute Epic game files
  or assets. An automatic download flow is planned post-1.0 (explicit user action).
- **Single-player only** — the local player plus bots; no LAN/online co-op.
- **New installs start clean** — no migration from old Athena data.
- **Open-source + license compliance** — GPL-3.0 for Erbium/backend derivatives, BSD-3
  notice for Cobalt, MIT notices for Syndicate-derived code, full third-party notices in
  every release bundle.

---

## 1. v1.0 — Offline playable season

### 1.1 Offline guarantee `[v1.0]`
- No internet connection required at any point after install.
- Zero external HTTP/DNS/UDP requests during normal operation: no Epic endpoints, no
  telemetry, no crash uploads, no Discord auth, no relay, no remote fonts/assets.
- Update check is **off** by default and strictly opt-in.
- All redirects (SSL/curl hook) target the local backend on loopback only.
- Verified by a network-isolation test (play a full match with only loopback allowed).

### 1.2 Launcher & profiles `[v1.0]`
- Single-season launcher shell (Play, Statistics, Profiles, Settings, Console), fresh
  Asteria design (not the old Athena layout).
- Local profiles: create/rename/delete, avatars (built-in + custom upload), selected profile
  persists.
- Per-profile progression mode toggle (`progression` / `unlock all`) wired to the backend;
  new profiles default to real progression.
- Local stats: matches, wins, top placements, kills, deaths, K/D, win %, playtime, by mode.
- Persistence of config, profiles, stats and saves under `%APPDATA%\Asteria` (or similar),
  with backup/safe-write for profile data.
- Launcher branding, keyart, title and theming for Asteria; no old season UI.
- Settings: gameplay (difficulty, bot count/names, edit-on-release, reset-on-release, FOV),
  launcher, mods, advanced (paths/ports, logs, node). Only wire options that work on 24.30;
  drop ones that became native/irrelevant.

### 1.3 Core play flow `[v1.0]`
- One-click Play: start local services (MongoDB, backend, matchmaker), launch client,
  sign in locally, enter lobby.
- **In-game playlist picker**: the user selects a mode in 24.30's playlist select UI and
  presses play; the client's playlist/ticket request tells the local backend which playlist
  to launch. The backend starts (or reconfigures) the game server host for that specific
  playlist/mode — not a fixed prewarmed playlist.
- Bot fill for every supported mode; configurable bot count/difficulty/names.
- Match lifecycle: pick playlist in-game → host starts → join → play → return to lobby →
  pick next mode without restarting the launcher; host recycle on match end/leave/win.
- Stop All cleanly tears down every child process (no orphan node/mongod/host/client).
- Robustness: retry on login abort, watchdog/timeout for stuck login/load, recover from host
  death; clear logs (launcher + per-session host/client/backend logs).

### 1.4 Game modes `[v1.0]`
Queue every core mode that exists in 24.30:
- Battle Royale: **Solo, Duo, Trio, Squad**
- **Zero Build** variants of the same
- **Arena** and its variants (Solo/Duo/Squad; exact 24.30 playlist set to be read from the
  client) — playable offline against bots with Hype awarded; Ranked replaced Arena in 24.40,
  so 24.30 uses Arena/Hype.
- Mode selection happens in the **in-game playlist picker**; the launcher only hosts the
  local services and game server.
- Matchmaker maps each requested playlist to the correct 24.30 playlist asset and Erbium
  game rules (team sizes, building on/off, storm, bots) and starts the host accordingly.
- **Creative** — see 1.5.

### 1.5 Creative parity `[v1.0]`
- Play 24.30 Creative islands locally, fully offline.
- **Curated map approach**: Asteria offers a curated catalog of specific supported maps,
  downloaded (explicit user action) and then playable offline. Not an arbitrary grab of any
  island.
- Local pack format for island data so curated maps (or locally authored ones) load without
  Epic services; import/export supported.
- Asset resolution for islands (prefabs, galleries, props, devices) must come from the
  user's 24.30 install or pack-supplied content only.
- Device logic supported to the extent the 24.30 client/gameserver can run it offline;
  islands using unsupported/online-only devices must fail clearly, not silently.
- Open R&D item: how real Creative islands are represented (UGC bundles/asset manifests) and
  what a pack must include to be playable. Requirement is the capability; format TBD.

### 1.6 Backend content & progression `[v1.0]`
- Local accounts/auth (no Epic account), profiles (athena/common_core), locker, cosmetics
  unlock/ownership, item grant, battle pass/level/XP, quests/challenges, shop/currencies
  (local, offline-safe).
- Loot pool served by backend/Erbium for 24.30 defaults (floor loot, chests, vending,
  ammo/heals, boss drops) matching the 24.30 season content.
- Career/stat writes per match (wins/kills/deaths/playtime/top placements) persisted locally.
- Content pages/CMS served locally: title screen, playlists, keyart, discovery tiles, news
  (no remote CDN).
- Backend API coverage sufficient for a 24.30 client to log in, load profiles, locker, shop,
  quests, matchmaking and rewards without errors.

### 1.7 24.30 compatibility layer `[v1.0]`
- Client redirect (Cobalt or replacement) with working signatures for 24.30; no TLS/Epic
  dependency at runtime.
- Local auth/login flow accepted by the 24.30 client.
- Erbium game server running 24.30 host on the Chapter 4 island (Apollo) with bots, storm,
  loot and match end; per-build pattern verification for 24.30 (no hardcoded 10.40 offsets).
- Client QoL hooks only where needed on 24.30 and always signature/reflection based.
- Any 24.30-specific endpoints/response shapes (versioncheck, matchmaking tickets, profile
  schema, quests, EOS/online checks) handled locally.

### 1.8 Quality, performance & stability `[v1.0]`
- Reference hardware = owner's machine: AMD Ryzen 7 5800X, 16 GB RAM, NVIDIA RTX 3060,
  NVMe SSD, Windows 11 x64. Target launch-to-lobby ≤ 30s on this machine.
- Full-match playtest pass in every v1.0 mode (solo/duo/trio/squad, ZB, Arena, Creative).
- Smoke test in CI/scripts: launcher boots, backend responds, services start/stop.
- No leaked child processes; clean exit paths on every error branch.
- Logs retained per session, enough to diagnose failures without guesswork.
- Reproducible builds: scripts/CI build launcher + all DLLs + release bundle with licenses.

---

## 2. Feature updates (post-1.0)

### 2.1 Editable loot pool `[update]`
- The entire loot pool served by the backend/Erbium is customisable from the launcher UI.
- Covers: floor loot, chests/supply drops, vending machines, heals/shields/ammo/utility,
  weapons with rarity/attachment/level rules, boss/mythic drops, storm/event loot.
- Per-mode overrides (e.g. ZB vs build, Arena vs casual) and saved presets.
- Import/export loot configuration (JSON) to share setups; reset to defaults.
- Changes apply on next match without editing source or rebuilding backend/Erbium;
  validated (unknown item IDs rejected with clear error).
- Persistence and schema versioning so updates don't wipe customisations.

### 2.2 Career mode & tournaments `[update]`
- Career progression through Arena: earn Hype, climb divisions/leagues, persistent across
  sessions; track Hype history/career stats.
- Hype unlocks entry to custom tournaments (defined locally: format, mode, entry threshold,
  scoring).
- **Game-limited tournament sessions**: once a user queues game 1 of a tournament, the
  session unlocks N games (e.g. 8) to be played at their own pace, rather than a real-time
  window. Implementation is TBD (e.g. an effectively unlimited in-game time limit, or a
  cleaner game-count tracking approach).
- Tournament rewards grant V-Bucks and/or cosmetic skins locally into the profile; rewards
  must never be lost on crash (atomic grant under account lock).
- Launcher UI for career progress and tournament list/entry/results.
- Configurable/custom tournament definitions (local files/presets) so seasons can be themed.

### 2.3 Custom LTMs & backports `[update]`
- Support custom LTMs configured without rebuilding the app: playlist/mode mapping, CMS
  label/description/image, loot/rules overrides, availability toggle.
- Backported LTMs — e.g. **Reload** with its original map — as local content/mode packs;
  content is rebuilt/captured inside 24.30's asset set (raw newer-build assets are not
  required to load).
- LTM management in the launcher: enable/disable and reorder/assign LTM tiles to the
  client's playlist slots (whatever 24.30 exposes).
- Content packs may carry map data, assets, rules and loot definitions; loading is offline.
- Document the porting recipe (required data, backend hooks, Erbium mode branch).

### 2.4 Additional customisation `[update]`
- Custom season theming/text (keyart, logo, titles, news, loading copy) via a local theme
  folder instead of rebuilds.
- Item/shop/quest/battle-pass content authoring or import for the custom season.
- Configurable difficulty/bot behaviour presets beyond the defaults.
- Customisation boundary for now is gameplay/content only; in-game UI/branding changes
  (Asteria marking on the client frontend) are deferred to future.

### 2.5 Automatic 24.30 build download `[update]`
- Asteria can download/install 24.30 on request (explicit user action); offline runtime
  still never initiates network requests on its own.
- Link source, verification (size/hash) and extraction flow to be defined.

---

## 3. Future

### 3.1 Save the World `[future]`
- Full Save the World support: STW profile support in backend (heroes, schematics, missions,
  progression) and full mission hosting offline in the game server.

### 3.2 Other `[future]`
- In-game client customisation/branding (Asteria marking, UI textures/labels).
- Controller remapping/custom binds beyond 24.30 native settings (only if needed).
- Statistics extras: graphs, trend views.
- Additional languages/localisation.

---

## 4. Non-goals (for now)

- Online multiplayer over the internet, Epic accounts, real Epic services.
- Distributing the Fortnite client, builds, or Epic assets.
- Supporting builds other than 24.30 (single-season project).
- Ranked v1 (introduced 24.40) and any post-24.30 systems.
- Mac/Linux clients.

---

## 5. Open questions / investigations

1. **Creative data model** — what must a curated island pack include (bundle, asset manifest,
   device data) and how much runs offline on 24.30? Format and curation tooling TBD.
2. **Reload backport** — rebuilding the map within 24.30 asset constraints and what mode
   rules Erbium needs.
3. **Arena specifics** — confirm exact 24.30 Arena playlists and Hype config from the
   client's playlist manager.
4. **Zero Build playlist coverage** — confirm the exact 24.30 ZB mode set from the client.
5. **24.30 auth path** — exact login/versioncheck flow with Cobalt or alternative, and
   whether EOS/online checks block offline launch.
6. **Erbium on 24.30** — verify host boot on Apollo map, ready handshake, bots/loot/storm,
   and dynamic per-playlist host start.
7. **Tournament session mechanics** — how to implement game-limited sessions cleanly
   (in-game time limit hijack vs backend game counter).
8. **STW feasibility** — full mission hosting on the 24.30 game server.
9. **Save/data layout** — profile/DB schema, backup/restore, no migration needed for v1.0.
10. **Auto-download source** — link/mirroring and licensing for the planned 24.30 download.

---

## 6. Acceptance checklist (v1.0)

- [ ] Fresh machine, no network: install, create profile, Play, finish a Solo match, see
      stats update.
- [ ] Each mode (Solo, Duo, Trio, Squad, each Zero Build variant, Arena variants, Creative):
      select it in the in-game playlist picker, host starts for that playlist, play, return
      to lobby, pick another mode (≥3 cycles) with no crash/orphan process.
- [ ] Arena variants: Hype awarded per match, persists after restart.
- [ ] Creative: download one curated map pack, then play it offline.
- [ ] No external requests captured during a full session (packet/loopback test).
- [ ] Full logs for each session; `Stop` and crash paths leave zero child processes.
- [ ] Release bundle includes all third-party license texts and passes the offline/lint
      checks; no dead toggles in Settings.

# Bot behaviour plan

Order is chosen so each PR is small, testable offline, and improves visible behaviour early without turning
bots into aim/building robots. Pure decision logic goes into a `SpectraBots/*.h` header so it can be reasoned
about and unit-tested without the engine; the integration header only fills snapshots and executes actions.

## Phase 0 — Baseline + instrumentation (one small PR)

Goal: know what bots actually do on 24.30 after the drop fix and before adding complexity.

- Add/extend log counters by tier/style: time from landing to first gun/chest, loot stalls > 2 s,
  unreachable targets, chests opened per bot, farm events/mats gained, wall takes attempted/succeeded,
  edits by shape, peeks opened/exposed time, build-fight states, pressure/flee decisions.
- Use existing `SyndicateTelemetry` + `bot.log`; add a local gitignored `dev/bots/analyze-log.py` script
  (not committed) to summarize a match log.
- Verify PR #16 live: `hotdrops`, `poi fallback`, jumps spread; count `bus jump accepted` vs
  `waiting for reachable loot POI` (should be ~99 jump accepted, ~0 waiting after HotPois ready).
- Enumerate 24.30 edit piece classes (`PBWA_*_C`) and pickaxe/glider registry assets at runtime once,
  log counts (dev-only env flag), to avoid guessing class names/paths.
- Acceptance: baseline numbers recorded; no behavior change except PR #16.

## Phase 1 — Skydive, cosmetics, loot speed, farming that works

### 1a. Skydive then glider

- Fix `UpdateBotLanding`: remove `if(!Dive) OpenBotGlider`; keep skydive while above deploy altitude even
  when far from the target or on a curved path; use per-bot `GlideDivePitch`/`GlideCruisePitch`,
  horizontal steering, and vertical clearance to `LandSpot`/ground.
- Open glider only when descending below a target height (start with game auto-open detection; verify
  24.30's threshold in a test run; fallback manual at ~`GlideOpen` above ground if auto doesn't fire for
  bots). Once `IsParachuteOpen` is true, switch to glide horizontal speed/steer; no more dive pitch.
- Keep `EarlyChapterOne` custom flight path, gated the same way; keep individual dive/glide style roll.
- Tests: pure landing altitude/state unit test (if extracted) + log assertions. Acceptance: bots visibly
  skydive from jump; glider opens below ~X m above ground; no bot opens on first air tick.

### 1b. Random skin/pickaxe/glider

- Validate PR #16 registry outfits on 24.30 (`outfit: this build has N outfits`, `outfit=<CID>`).
- Switch `ApplyBotAccessories` pickaxe/glider to asset-registry lookups (`AthenaPickaxeItemDefinition`,
  `AthenaGliderItemDefinition`) with deterministic fallback to known-good default; optionally backpacks.
- Preload/cache outfit assets; keep per-bot random but stable across respawn; log failures once.
- Acceptance: >90% of bots have non-default outfit/pickaxe/glider in a 99-bot match; no missing-asset
  spam; no spawn hitch regression.

### 1c. Fast landing loot

- Fix loot stalls: tighter target timeout (<2-3 s no progress), switch to nearby floor gun/next chest,
  fix roof/attic/entrance arrival, reduce `standing still near target for 7 s` to near zero.
- Put landing priority: nearest reachable gun/floor pickup and reachable landing chest; reserve/claim
  targets to avoid 3 bots on one chest; avoid climbing/storm detours during first 10 s unless weapon is
  there.
- Prefer floor gun in reach over unreachable chest; open nearest chest; pick up ammo + second gun.
- Add logs `loot: gave up X after Ns`, `loot: grabbed gun in Ns`.
- Acceptance: median time-to-first-gun after landing < ~10 s; chest/stall log counts drop sharply;
  >90% bots armed before storm phase 2 (or match end).

### 1d. Farming materials

- First find why `UpdateFarming` never runs (phase/gating); verify `farm: indexed N` > 0 on 24.30 for
  trees/rocks/cars; extend index if only some actor classes are found.
- Tune targets by skill and mode: standard BR early wood ~150-300, total ~300-500; late stone/metal; Arena
  mode separate profile higher (TBD with user), cap per actual 24.30 limits; stop at cap; farm on rotation
  where possible; never during combat/storm/heal.
- Use real harvest yields (not synthetic +8/6) or match the game's weak-point/yield as closely as server
  APIs allow; optional skill-based weak-point chance.
- Add `farm: start/heading/swing/done` logs + telemetry. Acceptance: visible farming in matches; bots
  arrive at fights with >100 wood; no farm loops/stuck >3 s.

## Phase 2 — Piece control, peeks and real edits (Hard/Pro first)

### 2a. Edit planner + shapes

- New pure header `BotEditPlan.h` (or similar): pattern catalog with prerequisites, piece type (wall 3x3
  vs floor/roof/stair 2x2), cost/time, required skill, success chance, cooldown.
- Patterns supported first by available server classes: window/top-right peek/arch/door/reset; floor/cone
  deny; stair/floor/roof edits if classes exist. Enumerate 24.30 classes in Phase 0 to map names.
- Human-like execution: `BotEditShotDelay` stays; add per-pattern edit duration + failure chance; failed
  edit resets/holds; never instant chain.
- Right-hand peek: choose right-side opening + stance offset (stand so the opening is on the bot's right
  side/camera shoulder, strafe slightly left/back) and send shot after delay; validate visually/telemetry.
  If tile-level classes are unavailable, document this approximation rather than claiming exact tiles.

### 2b. Piece control loop

- Extend wall-take into a real loop: detect contested enemy wall around target; break (pickaxe/shoot) +
  claim with own wall (existing `CantBuild_`/`ReplaceBuildingActor` machinery); react if enemy re-takes;
  skill-gated (Hard/Pro, occasional mistakes at Hard).
- Enemy-cell control: when close and enemy visible/known, place floor/cone/walls around their cell to
  deny height/escape; prioritize cone/floor over their ramp; only when build range/LOS allows.
- Self-box remains for low health; distinguish self-box vs enemy-box in state/logs.
- Unit tests for pure planner (cell choice, ownership, cooldown, failure); log markers
  `wall take: attempt/denied/placed/retake`, `piece control: ...`.
- Acceptance: in Hard/Pro fights, bots take walls and cone/floor opponents occasionally, not every fight;
  Easy/Medium don't box-fight like pros; no wall-take spam/stuck.

### 2c. Higher-tier peeks/edits

- Hard: window/arch peek, reset, basic right-hand. Pro: right-hand peek, top-right/triangle if available,
  double edit (floor->cone) for height, occasional failed edit; no triple edit until stable.
- Add double/triple edit chains only after movement/height support is solid; gate to Pro with human cadence
  and cancellation; log each step/outcome.
- Acceptance: Pro lands occasional edit peeks and height retakes without teleporting pieces; lower tiers
  visibly slower/fewer edits; no crash from ReplaceBuildingActor paths.

## Phase 3 — Context layer (defensive vs pressure)

- New pure `BotCombatContext` (or extend `BotSurvival`) with advantage state from observable info:
  own HP/shield, enemy visible/known HP/shield, height, distance, mats, weapon roles/reload, DBNO,
  nearby third parties, storm, teammate status.
- States: `Heal/Disengage`, `Defend/Box`, `Even`, `Pressure`, `Finish`.
  - Low/critical: box/heal/retreat (existing survival), avoid peeks if third party/pre-aimed.
  - Advantage: take wall/height, spray with AR/SMG when enemy reloading/low, close for shotgun at close
    range, pickaxe only vs DBNO/near-dead/reloading at ~<200-300 units; do not chase into storm/third party.
  - Even: trade with cover, reset peeks, don't over-peek.
- Skills: Easy/Medium mostly defend/box and only push when clearly ahead; Hard/Pro pressure and finish more;
  style (`Press`) shifts thresholds; no hidden HP/damage/aim bonuses.
- Add telemetry `advantage`, state transitions, pressure/pickaxe finishes; test pure decisions.
- Acceptance: low-health bots visibly box/heal; healthy bots with advantage push/spray/finish; no terminator
  behavior (e.g. 99 bots all rushing player); player survives first fight against Medium most of the time.

## Phase 4 — Balance and tuning

- Keep existing difficulty table as base; tune only behavior/frequencies, never raw stats:
  reaction floor (Easy 0.75-1.15 s, Medium 0.42-0.75, Hard 0.25-0.45, Pro 0.18-0.33), hit chance cap 0.92,
  build/edit cadence floors (Hard ~0.3 s, Pro ~0.25 s), edit-shot delay 0.32-0.70 s, peek windows.
- Add explicit "anti-sweat" limits: max consecutive pressure seconds, cooldown after boxing, chance to miss
  wall take/edit, third-party awareness throttle, no instant target reacquire after being hit.
- Run 10-match log review after each phase: kills/deaths by tier, player damage taken/TTK, box time,
  chest-to-gun time, farm mats, edit/wall-take counts; adjust only knobs that show problems.
- Update `docs/feature-list.md` status/notes as phases land.

## Decisions (answered by user)

1. **Arena farming:** separate Arena profile with high targets — farm toward ~500 wood / 300 stone /
   300 metal and keep farming on rotations. Normal BR stays lighter. 24.30 caps: 999/type standard BR,
   500/type Arena; Arena has boosted harvest. Higher divisions/tournaments get earlier/higher farm
   priority (read from `arena-session.json` or `TILTED_ARENA_DIVISION` / `TILTED_ARENA_TOURNAMENT`).
2. **Bot strength:** Medium easy, Hard competitive, Pro rare (Pro usually wins 1v1 but can be outplayed);
   keep human-like hesitation/misses/peek times.
3. **Edit visuals:** use 24.30's existing `PBWA_*` piece classes plus new edit-pattern/class code in the
   bot layer; approximate right-hand peeks from those (closest available opening class + stance/rotation).
   No new game asset/mesh classes; document any cut 24.30 cannot represent exactly.
4. **Cosmetics:** all installed build cosmetics (full 24.30 registry for outfits, pickaxes, gliders;
   cached/preloaded, failures logged once).
5. **Performance:** instrument first in Phase 0 (tick time, per-bot planner cost), then choose an
   overhead budget based on measured 99-bot host tick times. Keep planners cached/throttled by default.
6. **Tier coverage:** all tiers get the basic mechanics (wall takes, farming, boxing, basic peeks);
   Hard/Pro increase the frequency/chance of flashier mechanics (piece control, right-hand peeks,
   multi-edits, pressure/finish plays). Scales by probability/speed/accuracy, not hard locks.

## Status: the PR series

One logical change per PR, stacked in the order below (each PR's base is the previous one, except the docs
PR which targets `main` directly).

| PR | Branch | Phase | What it adds |
|---|---|---|---|
| #24 | `docs/bot-behaviour` | — | these three documents (base `main`) |
| #25 | `feat/bot-metrics` | 0 | pure `BotMetrics.h` counters fed from the bot log, `bot metrics:` summary + telemetry |
| #26 | `feat/bot-edit-plan` | 2a | pure `BotEditPlan.h` pattern catalog (window/right-hand/arch/reset), per-tier success and cadence, right-hand stance in every peek |
| #27 | `feat/bot-piece-control` | 2b | pure `BotPieceControl.h`: proactive wall replace on an intact enemy wall, re-take hold, floor deny, per-tier fumble |
| #28 | `feat/bot-combat-context` | 3 | pure `BotCombatContext.h`: advantage score and Heal/Defend/Even/Pressure/Finish states driving press, peek and cover decisions |
| #29 | `feat/bot-farm-yield` | 1d | weak-point pickaxe hits by tier, per-prop material yields instead of one flat number |

Each landed behaviour PR also adds a test under `src/dlls/erbium/Validation/` (`bot-metrics-test`,
`bot-edit-plan-test`, `bot-piece-control-test`, `bot-combat-context-test`, `bot-farm-yield-test`), built with
`cl /EHsc /std:c++17 /I ..\Erbium\Erbium\Private\SpectraBots <test>.cpp`.

Not in this series (still open from the plan): double/triple edit chains (need movement support first),
floor/cone edit classes on 24.30, tournament profiles (post-1.0).

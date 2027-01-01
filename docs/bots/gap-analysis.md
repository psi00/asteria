# SpectraBots vs requested list — gap analysis

Snapshot of `src/dlls/erbium/Erbium/Erbium/Private/SpectraBots/SpectraBotsIntegration.h` and helper headers
taken during the first bot-behaviour review, plus a status pass over the PRs that followed it. The findings
below are the original review; where a PR since changed the picture, the status table at the end says what
landed. Log figures quoted here came from a run **before** the drop-spread and skydive fixes were loaded, so
they are baseline evidence, not current behaviour.

## Already implemented (sometimes partially / broken trigger)

| Area | Existing code | Notes |
|---|---|---|
| Drop/landing targets | `ChooseLandingPoi`, `HotPois`, `TryGroundSpot`, `PoiSpots` | PR #16 fixes drop region caching / bus clumping. Still needs live validation. |
| Skydive/glide | `BeginBotSkydive`, `RollGlideStyle`, `UpdateBotLanding`, `OpenBotGlider` | **Bug found:** glider opens immediately when not in a narrow "Dive" condition. See below. |
| Random outfits | `SelectRandomOutfit`, `SaveBotOutfit`, `RestoreBotOutfit`, `ApplySelectedOutfit` | PR #16 added asset-registry outfits for modern builds. Pickaxe/glider still hardcoded old IDs. |
| Loot plan | `BotLootPlan.h`, `UpdateLootPhase`, `UpdateLoot`, `PoiLootLeft`, `LootGunOf`, `Consider` | Role/rarity scoring, loadout goals, emergency gun, combat interrupt, landing chest. Needs bug fixes for stalls/unreachable targets. |
| Farming | `BotSustain.h` (`WantFarm`, `Wanted`, `PropScore`), `EnsureFarmIndex`, `UpdateFarming`, `HarvestBlockingWall` | Indexes `ABuildingSMActor` props, pickaxe swing gives mats; no run in last log. |
| Build fights | `BotBuildFight.h`, `UpdateBuildFight`, `BuildCover`, `BuildCone`, `BuildFightPeek` | ShotBlock / HeightContest / BoxFight states; build->swap shotgun->peek->shoot->recover loop; reaction/build delays by tier. |
| Box defense | `UpdatePanicBox`, `UpdateBoxDefense`, `BuildCover` with `BoxFace` | Boxes self on damage/low health, repairs walls, roofs against above. |
| Wall takes | `UpdateWallTake`, harvest eligibility in `HarvestBlockingWall` | Only **after** bot breaks an enemy player wall; places own wall in vacated slot and edits arch/window. No proactive wall replace on intact enemy wall. |
| Edit peeks | `BotEditOwnPiece`, `BuildFightPeek`, `BotEditShotDelay`, `PeekTimer` | Whole-piece class edits: ArchwayLarge/Archway/WindowC/Windows/BrickWindows; no right-hand-specific stance; no floor/cone/stair multi-edits. |
| Survival / context | `BotSurvival.h`, `UpdatePanicBox`, `UpdateCombat`, `StyleOf`, `FightBack`, `FleeOrHide` | Low-health flee/hide/heal, box on burst damage, push/contest when healthy; partial advantage logic via `EnemyVitals`, style `Press`. |

## Per-request gaps

### 1. Bots jump and skydive rather than instantly pulling glider

**Bug:** in `UpdateBotLanding`:

```cpp
const bool Dive = !B.GlideBend && P.Z - B.LandSpot.Z > B.GlideDiveHeight && D < (P.Z - B.LandSpot.Z) * B.GlideDiveRatio;
if(!Dive) OpenBotGlider(B.Pawn);
```

`Dive` is false whenever the bot is far horizontally from its landing spot (or `GlideBend` is active, or the
height ratio is not yet met). `OpenBotGlider` is then called on the **first air tick**, forcing the glider
open immediately after the bus jump. This matches the user report exactly. `GlideOpen` is 4200-6000 units
(42-60 m) while many guides/game behavior put auto-deploy around ~10,000 units (~100 m) — verify 24.30's
actual `bIsParachuteOpen` auto threshold in game logs/observations before picking the number.

Needed:
- Never call `OpenBotGlider` just because `!Dive`; keep skydiving while above a deployment height.
- Steer skydive toward `LandSpot` with per-bot dive/cruise pitch and speed (existing style roll can be reused).
- Open glider only when below a target height above ground/landing spot (or when the game auto-opens it;
  detect `IsParachuteOpen` and switch to glide inputs), then glide to spot.
- Keep `EarlyChapterOne` custom velocity path, but gate on vertical clearance too.
- Add log markers: jump height/landing target, glider-open height/time, landed accuracy.

### 2. Random skin / pickaxe / glider

- PR #16 added `BotRegistryOutfits()` to modern outfit selection and path fallback via
  `SyndicateRegistryOutfitPath`; old log had 684 `outfit: no complete alternative loaded; retaining visible
  fallback` and 0 `outfit=` successes, so live validation after new DLL is required.
- `ApplyBotAccessories` still picks **hardcoded old** `Pickaxe_ID_*` / `Glider_ID_*` paths with
  `/Game/Athena/Items/Cosmetics/{Pickaxes,Gliders}/<Id>.<Id>`. On 24.30 these may fail or resolve differently,
  same as outfits did. Also `ApplyBotAccessories` only picks a glider/pickaxe if item loads; no registry.
- Check outfit registry works in 24.30 (logs `outfit: this build has N outfits` then `outfit=<CID>`).
- Use registry assets for `AthenaPickaxeItemDefinition` / `AthenaGliderItemDefinition` (and optionally
  backpacks/contrails) with fallback to known-good 24.30 defaults; keep `DefaultCosmetics` option for
  all-default rare bots? (Current default flag probably for special bots; decide.)
- Randomize per bot consistently for the whole match; persist through respawn/reboot/recycle; cache loaded
  assets to avoid hitches; log missing assets once.

### 3. Prioritise finding a chest and weapon quickly on landing

- Existing system already sets `B.LootTarget = B.LandingChest` on landing and `BotLootPlan` weights missing
  guns/chests; log shows 196 `loot: seeking` vs only 13 `loot: opened chest`, 31 world guns equipped,
  17 `temporarily skipping unreachable target`, and multiple `loot: standing still near target for 7 s,
  skipping it`. That is a **pathing/arrival/stall problem**, not a missing loot planner.
- Likely causes to investigate: roof-drop / attic chests, indoor entrance routing, height limit, chest
  behind walls, target oscillation, `CommittedChest`/`VisibleToBot` gating, no timed fallback to a nearby
  floor gun, landing chest claimed by another bot, and bots looting while storm/rotation is urgent.
- Desired behavior: after landing, prioritize nearest visible/accessible weapon source (chest or floor gun);
  open/collect weapon within a short time, then ammo + shotgun/primary completion; drop unreachable target
  after a short timeout and pick the next closest one; no 7 s standing; contested landing chest switches to
  nearby alternative.
- Add explicit fast-start timers: `WeaponWithin` target, `ChestAttemptTimeout`, `StallTime` smaller, and
  prefer floor guns at feet over unreachable chest (existing `CommittedChest` partly does this).

### 4. Farm materials, especially arena/tournament (TBD)

- `BotSustain`/`UpdateFarming` exists (target 500 total, farm until 750, radius 2500, wood then stone/metal,
  class-name/resource-type filtering, `FarmProps` indexed from `ABuildingSMActor`). Last log had **0**
  `farm: indexed` / `farm: heading` / `farm: done`: `UpdateFarming` never ran. Need find where it is gated
  (likely `LootPhase == Farm` never reached because bots stayed in `LootPoi`/flee/storm, or `Engaged` true,
  or only called in patrol branch).
- Check `EnsureFarmIndex` finds trees/rocks/cars on 24.30: are those actors `ABuildingSMActor`? If not, the
  index is empty. Validate with log `farm: indexed N farmable props`.
- Arena/tournament: mode detection exists (`ArenaMatch()` / playlist), use a separate tuning profile when
  available; target higher (e.g. 500-750 total, wood at least 300, brick/metal for endgame) but TBD with user.
- Make farming opportunistic: gather on rotation (hit trees/rocks along path), farm when safe after kit,
  stop at cap, don't farm during combat/storm/while healing; prioritize wood early, stone/metal late.
- Weak-point hit chance by skill is a nice human-like detail; at minimum verify per-hit material gain and
  not 999-style silent stacking (currently `*Stack = min(999, +8/6 per hit)` is bot-only copy of income;
  real pickaxe harvest should match actual game yields).
- Add log markers `farm: start/heading/swing/done` and telemetry counts.

### 5. Piece control (take walls, box opponent, deny pieces)

Current state:
- `UpdateWallTake` runs only when `HarvestBlockingWall` breaks a **player-built enemy wall** during
  navigation/blocking and `Skill >= 2`; it waits `.35/.75 s`, checks `CantBuild_`, spawns own wall in same
  slot, then edits arch/window and sets `WallAttackTime`. It is not a general wall-replace loop against an
  intact enemy wall, does not pickaxe/build the opponent's wall while they hold it, and has no re-take/hold
  loop when the enemy replaces it.
- `UpdateBoxDefense` repairs missing/weak walls around the bot and roofs against an opponent above; it is
  self-defense, not boxing *the opponent*.
- `BotBuildFight` BoxFight builds a wall between, peeks, shoots, recovers; `ContestCone` places cone above
  enemy; `UpdateCombat` has `piece control: coned opponent` and `BuildCone` overhead. No systematic
  "own the cells around the opponent" (floor/cone/wall around enemy) or cone/floor deny planning.
- `UpdatePanicBox` boxes self with 4 walls + roof; no opponent-centered box.

Needed (Hard/Pro first, lower tiers only basic wall + peek):
- Wall-claim planner: detect enemy wall in front/around target; pickaxe/shoot it down while holding build
  input state; immediate replace with own wall; verify ownership (`Team`, `bPlayerPlaced`), handle
  `CantBuild` denial; human-like delay jitter and failure chance.
- Enemy-cell control: when enemy is within 1-2 tiles and visible/known, place floor/cone/walls around their
  cell (not through walls/out of build range); prioritize cone/floor deny when they try to ramp/jump.
- Hold loop: if they replace our wall, notice and re-take; if low mats/health, fall back to self-box.
- Add pure-logic planner header + unit tests (piece ownership/cell choice/cooldowns/failure), engine layer
  only executes Native placements; log every action with outcome.

### 6. Right-hand peeks and better editing

Existing:
- `BotEditOwnPiece` tries class suffixes from an allow-list; `BuildFightPeek` picks `ArchwayLarge/Archway`
  near (<900) or `WindowC/Windows/BrickWindows` far; `BotEditShotDelay` 0.32-0.70 s; resets via
  `BotEditOwnPiece(..., {"Solid"})` or replacement wall.
- No right-hand stance (camera/pawn offset relative to opening), no triangle/top-right peek, no door/stair
  /floor/cone edits, no double/triple edit chains. Need enumerate actual 24.30 `PBWA_*` edit classes to see
  which shapes exist and whether per-tile edits are representable on server (likely whole-piece classes
  only). If whole-piece only, implement "right-hand peek" as: choose right-side opening piece + stand/strafe
  left of opening, face right edge, crouch/lean if available; expose only right shoulder visually.
- Add edit planner with named patterns: window, right-hand window/triangle, arch, door, floor->cone,
  cone->stair? (only if classes exist), roof/stair edit, reset. Each has per-tier success chance, time
  cost, crosshair movement equivalent, cooldown, and failure outcomes (no edit/log fallback).
- Multi-edits (Hard/Pro only): scripted floor/cone/wall chains tied to ramp/height contest, with human
  cadence (e.g. 100-200 ms between pieces at pro, slower at hard; never 0 ms); movement/jump support
  needed; cancel safely if a piece fails or bot is shot.
- Balance: do not let bots edit perfectly; occasional failed edit/wrong tile at Hard and Pro; keep peek
  window 0.5-0.9 s at hard/pro and 1+ s at lower tiers; existing reaction/aim tables remain.

### 7. Contextual play (low health box/defensive; advantage pressure/spray/pickaxe)

Existing:
- `BotSurvival.Arbitrate`: FleeOrHide on critical health + threat if not `MustFight`; `MustFight` when
  cornered/close/weaker enemy; BoxUp on burst damage; BuildFight when enemy in range.
- `UpdatePanicBox`: on damage boxes self, but healthy Hard/Medium bots often wall + fight back / ramp
  contest instead of turtle; `StyleOf` `Press` changes push probability; `FightBack`/`RampPushTime` push.
- `EnemyVitals` exists in survival snapshot; `UpdateCombat`/`UpdateBuildFight` have distance/height/mats/
  weapon state. No unified advantage score; pressure is coarse (`PushPct`, distance + HP gates); no
  reload-aware or DBNO/low-HP pickaxe/spray finisher; healing between fights exists in `BotSustain`.
- Last log showed 55 bots "escaping to safe spot" in huge storm (pre-fix bus bug) and 3 boxing; not
  representative after fixes.

Needed:
- Pure `CombatContext` (or extend `BotSurvival`) computing advantage score from own HP/shield, enemy
  visible health/shield, height, distance, materials, weapon/range, reload state, DBNO, third-party
  distance/count, storm timer, teammate status; quantized states: Disengage/Heal, Defensive/Box, Even/Trade,
  Pressure/Push, Finish (low/DBNO/reload).
- Contextual actions: low health -> box/cover/heal (existing), don't peek if enemy pre-aiming/third party;
  advantage -> take wall/height, spray AR/SMG at reload/weak enemy, close for shotgun/pickaxe finisher only
  at very close range vs DBNO/near-dead/reloading; avoid chasing into storm/third parties.
- Difficulty/personality: lower tiers rarely pressure and box earlier; Hard/Pro use advantage & finish;
  style weights (aggressive/defensive/sniper) adjust risk thresholds, not hidden stats.
- Balance guardrails: enemy HP info should be human-available only (hit markers/visible/known), no
  wallhack; pressure requires LOS/awareness; cap how often bots all-in; preserve reaction delay/first-shot
  settle; add cooldowns and "respect the player" when player has height/mats.

## Status of the follow-up PRs

| Phase | PR | State |
|---|---|---|
| 0 baseline instrumentation | `feat/bot-metrics` | counters + `bot metrics:` summary line |
| 1a skydive then glider | #17 `fix/bots-core` | landed in code: glider no longer opens on the first air tick |
| 1b random outfit/pickaxe/glider | #16, #21, #22 | outfit + pickaxe registry paths, fallback logging |
| 1c fast landing loot | #17 | target timeouts, floor-gun fallback, stall logging |
| 1d farming | #17, `feat/bot-farm-yield` | farm phase runs, 24.30/arena caps; yields + weak points here |
| 2a edit planner, peeks | `feat/bot-edit-plan` | pattern catalog, right-hand stance, failure chance |
| 2b piece control | `feat/bot-piece-control` | proactive wall replace, re-take hold, cone/floor deny |
| 3 context layer | `feat/bot-combat-context` | advantage score -> Heal/Defend/Even/Pressure/Finish |
| 4 balance + anti-sweat | folded into 2a/2b/3 | per-tier failure and cooldown knobs, no stat changes |

## Existing validation / telemetry hooks

- Pure-logic headers + tests: `Validation/` includes `loot-plan-test`, `survival-test`, `BotBuildFightTest`
  (check project/vcxproj includes—summary noted `Validation/` not in vcxproj/CI; tests run via MSVC command).
- Bot log prefixes: `bus:`, `skydive:`, `poi fallback:`, `loot:`, `farm:`, `edit:`, `wall take:`,
  `piece control:`, `combat:`, `box:`, `bot brain:`, `bot status:`.
- `SyndicateTelemetry` emits JSONL events (`bot_state`, `landed`, `checkpoint`, etc.) for offline analysis.
- Assistant does not live-test (no computer use); user validates in-game/logs after each PR.

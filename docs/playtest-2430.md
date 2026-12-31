# 24.30 playtest findings

What the 31/12/26 00:26–00:50 session shows in the logs, and what each report turned
into. Sources for every claim:

- Host (Erbium) log: `%LOCALAPPDATA%\FortniteGame\Saved\Logs\FortniteGame_2.log`
- Playable client log: `%LOCALAPPDATA%\FortniteGame\Saved\Logs\FortniteGame.log`
- Bot log: `<TILTED_SERVER_READY_FILE>.bot.log`
  (`%APPDATA%\Asteria\backend\Server\ready.pid.bot.log`)

## Fixed

### Bots die in the storm

Every bot in the session ended up outside the last circles; the last ~20 died to the
wall one after another while the human won.

- `MatchCircle()` read `AFortGameMode::SafeZonePhase`. On 24.30 that field is not
  maintained: `HandlePostSafeZonePhaseChanged` returns to the original function for
  21.10+ and never touches it. Every death line in the bot log says `circle=0`, and the
  `stormPhase` telemetry was 0 for the whole match, while the indicator's own phase
  advanced normally (`zone progress: ... radius=120000` → `95000` → … → `20000`).
  Because the late/final rotation tuning is keyed off the circle number, it never ran.
- `zone: leaving loot/combat to reach next safe circle` was logged for 300 rotations,
  but POI looting cancels a rotation until it turns *urgent*, and urgent only means
  "the walk to the circle no longer fits in the remaining shrink".
- `unstick: hopped toward destination` (2949) and `frozen watchdog` show the stragglers
  were not walking at all. The stuck rescue only accepted a bot that was already taking
  storm damage (`bIsInAnyStorm`) and out of combat for 10 s, which is too late and
  almost never true in a 100 bot lobby.

Fix: read the circle from the safe zone indicator, keep rotating while the bot is still
far from the next circle, and let the stuck rescue fire on an urgent rotation with a
short delay and cooldown while in the storm.

### Kill feed

`FinishElimination` and `PublishKnockFeed` flushed the victim player state *before*
writing `DeathInfo`, and bot states are kept dormant (`SetNetDormancy(1)`) to save
bandwidth. The write therefore never replicated: `killfeed: elimination ...` was logged
locally for 116 deaths, and nothing reached a client.

Fix: publish the state again after `OnRep_DeathInfo`, and report once per match whether
a per-controller elimination feed component exists at all (see below).

### Interactions (partial)

`ServerAttemptInteract` exists on both the controller (legacy stub) and
`FortControllerComponent_Interaction` on 24.30, but boot installed only the first one it
found, and the controller was resolved from a `static` computed on the first interaction
of the process.

Fix: hook both with their own original, resolve the controller per call, and log the
first distinct interactable classes so the next session shows what the player actually
reaches the server with.

## Open

### Augments

They are part of the build (the `PlayerAugments`, `PlayerAugmentsCode`, `PlayerAugmentsUI`,
`S24PlayerAugments`, `MusterPlayerAugments` and `RadicalPlayerAugmentTables` game features
all reach `Active`), and the server does grant them: the client logs
`OnRep_ReplicatedNumPendingAugmentsToGrant` four times over the match and opens
`WBP_AugmentSelector_HUD`. What fails is the hand-off:

```
LogFortBRAugmentSystem: ... failed to initialize Roll Component
LogFortBRAugmentSystem: ... failed to initialize Persistence Component
LogPlayerAugmentPersistence: Error: GetCollectionData() returned null. The season data
    may not be setup correctly, or the MCP might be configured with the wrong season.
LogAugmentGrantingSystem: LocalEquipSelectionTool failed to equip selector item;
    item entry invalid
```

So the selection tool item the granting system wants to equip has no valid entry on the
server, and the backend serves no augment collection data. Next step: grant the selection
tool item definition from the granting component's own properties when a player's pending
augment count goes up, and log the component's function/property names once so the exact
names are on record. That needs a playtest to confirm; it was not changed blind.

### Loot Island

Neither log has a single line about the island structure (`LightCastle_Wall_*`,
`RealityFortress_Wall_*`) being spawned, and the only island-related runtime errors are
the `BP_Milkshake_RandomEarthquakeManager` EQS probes failing ("not enough spawners
available for use"), plus the Cl4 content bundle for the island never being requested by
the server. The vault and the capture actor exist, which suggests the runtime-spawned
parts work and the level/streamed part of the island does not come in on the custom
`Asteria_Terrain` map. Next step: on the server, log every actor within 8 km of the vault
once it spawns (class + location) for one match, and compare against a Creative-mode
spawn of the island. That tells us whether the structures are missing at spawn time or
never spawned.

### Combat Caches

They are real 24.30 content: Combat Caches replaced supply drops in Chapter 4 Season 2
and appear on the map after the second or third circle. Nothing about them appears in the
logs, so this is a genuine gap rather than vanilla behaviour. Plan: after the third
circle, spawn the cache class the map itself names (`AFortAthenaMapInfo::SupplyDropClass`
/ `SupplyDropInfoList`) through `PickSupplyDropLocation`, then confirm the class actually
resolved before spawning so a miss cannot turn into a Ch1 supply drop.

## Not a bug

**Star Wars items.** 24.30 *is* the Star Wars "Find the Force" update: the DC-15 Blaster,
the lightsabers, the Force abilities and the Anakin/Obi-Wan/Darth Maul NPCs are all vanilla
24.30 content. Mythic DC-15 in a chest and Anakin on the map are correct for this build.

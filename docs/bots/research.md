# Fortnite mechanics and good-player behaviour

Research notes for 24.30 bot behaviour. Everything here is about *what a competent human does*, not a
specific exploit or a 1.0 aim-bot fantasy.

## 1. Bus drop, skydive, glider

- Players pick a landing spot before jumping based on loot density, contest level, and rotation distance to
  the next circle. Hot drops are a choice for fight practice, not the default for survival. Edge/unnamed
  drops give a cleaner loot path and a safer first fight.
- A normal jump is not "jump and immediately glide". Players skydive toward the target, angling the dive to
  keep speed, then deploy (or let the game auto-deploy) the glider near the ground. Community guides put
  auto-deploy around ~85-100 m above terrain, varying by patch/terrain; some players delay manual deployment
  over low elevation to land sooner. What matters for bots: **the glider is a late-descent tool, not the
  default state right after leaving the bus**.
- Good players spread their landings and land close to a loot route; they do not stack on top of each
  other. If contesting, they still land with a plan (weapon first, then fight).
- During drop, players adjust for the bus path and target distance: jump early for far targets, stay on
  the bus for close targets, and dive steeply when close. A bot should have a per-bot dive/glide style
  (already partly implemented) but never open the glider early.

Sources:
- https://gamertagmythras.com/blog/fortnite/best-fortnite-landing-spots
- https://theglobalgaming.com/fortnite/how-to-land-faster
- https://fnatlas.com (drop planner)

## 2. Early-game looting

- First priority after landing: a weapon. A chest or floor gun is worth more than a distant cosmetic loot
  detour. Next: ammo, heals, and a second weapon role (AR/SMG + shotgun is the standard core).
- Chest spawn points are probability-based per match, not guaranteed. A good player lands at a cluster of
  possible chest/floor spawns and checks the closest ones quickly; floor loot can be as important as
  chests.
- Looting should be efficient and interruptible. Players do not stand still for seconds on an unreachable
  chest, and they do not chase loot into the storm or into a known fight without a weapon.
- Loadout upgrading is role-aware: replace a grey SMG with a better primary, keep a shotgun and a heal
  stack; an extra pistol/sniper only after the core kit exists. Don't pick up a worse gun just because it
  is nearby.
- Good early-game players keep moving toward the next circle while looting; the loot route and rotation
  are planned together.

Sources:
- https://ggclan.com/news/fortnite-loot-spawn-rates-competitive-routing-guide
- https://gamertagmythras.com/blog/fortnite/best-fortnite-landing-spots
- Existing `BotLootPlan.h` design goals match these heuristics.

## 3. Materials and farming

- Standard BR material cap is **500 per type** (wood, brick, metal), 1500 total. Over-farming a capped
  material is wasted time; good players farm a working stock, not a high score.
- Material roles:
  - **Wood**: fast to build, lowest HP — main fight/box material.
  - **Brick**: middle build speed and durability.
  - **Metal**: slowest to build, highest HP — pre-built cover/endgame.
- Farm early/mid game when it is safe and especially while rotating; do not stand still farming in the
  open during a fight or late circle.
- **Weak point** (blue circle) hits give more efficient harvesting/break objects faster. Skilled players
  aim at it; bots should at least occasionally land weak-point hits at higher skill instead of being
  purely random swing timing.
- Sources: trees/pallets/fences give wood; rocks/boulders give brick; cars/vehicles/metal structures give
  metal. Wood is the priority for box fights; stone/metal matter more late game.
- Arena/competitive mode has siphon (kills heal) and its own material rules; exact 24.30 arena state is TBD
  in the feature list. Treat arena as **higher farm target + farm-on-rotation** until verified.

Sources:
- https://gamertagmythras.com/blog/fortnite/fortnite-mats-management-guide
- https://fortnitenerds.com/mechanics/building-grid-structural-hp-table
- https://thegamehaus.com/fortnite/fortnite-analysis-how-to-farm-efficiently/2019/01/07
- https://fortnite.fandom.com/wiki/Materials_(Battle_Royale)

## 4. Piece control (box fighting / wall takes)

Core idea: **whoever placed the piece between two players most recently owns/edits it**. Piece control is
not a flashy 30-edit clip; it is a repeating loop:

1. Claim/take the wall between you (replace an enemy wall with your own).
2. Own the pieces around the opponent (walls, floor, cone/roof) so you control the edit timing.
3. Damage through the piece: edit a peek, shoot, then **reset** or replace.
4. Hold the wall: if they take it back, re-wall/take it back immediately.

Good-player piece-control habits:
- **Wall replace/take**: weaken/break the enemy wall, immediately place your own wall in the same slot,
  confirm you own it before editing. High-level timing is around break + place in ~0.15 s, but ping and
  human reaction matter; bots need a human-scale delay/error, not frame-perfect replacement.
- **Cone/floor deny**: put a cone or floor over/under the opponent to stop them taking height or jumping
  into your box. Cone stacking/refreshing is used to keep ownership of a contested cell.
- **Boxing up**: four walls + roof/cone around yourself when low/under pressure; when boxing an opponent,
  place pieces around *their* cell so their edits are yours, not random walls only around yourself.
- **Don't edit before you own the piece**; don't hold W through the edit; reset every editable peek.
- **Turtle when losing**: if out of mats/health or being sprayed, hold a box, repair/replace pieces,
  look for a reset or exit rather than panic-editing a second window into a shotgun.

Sources:
- https://fortnite3.com/guides/piece-control-guide
- https://gamertagmythras.com/blog/fortnite/fortnite-piece-control-guide
- https://fortnite3.com/guides/advanced-building-techniques

## 5. Edits, peeks, and edit fights

- **Edit-shoot-reset** is the core combat edit: open a window/peek, fire, reset/replace in under ~0.5 s
  for fast players; the edit matters only if a shot is behind it.
- **Right-hand peek**: Fortnite's camera sits over the right shoulder, so editing/standing on the right
  side of a wall exposes less of the body and gives a natural right-hand angle. Community guides describe
  the top-right triangle / right-side window/door edits and "swing right" in box fights.
  - Server-side emulation note: if the game only exposes whole-piece edit variants, right-hand peek is
    mostly **stance/position + which opening variant** is used, not a per-tile server mesh edit. Verify
    what 24.30's `ReplaceBuildingActor` classes actually allow before designing around tile edits.
- **Common edit patterns**: window edit (center four tiles on a 3x3 wall), door (bottom-left/right two),
  top-right triangle peek, half-arch/ramp peeks; floors/roofs/stairs use a 2x2 grid.
- **Multi-edits**: double edit = floor -> cone (instant height + cover); triple edit = chain floor, cone,
  wall/ramp edits in a fluid motion while moving/jumping. These are movement/height tools first, shot
  tools second. They require precise movement; do not give low tiers this capability.
- Edit speed is crosshair efficiency and muscle memory; confirm-edit-on-release and edit hold time matter
  for humans. Bots only need believable outcomes: a short delay from opening to first shot
  (existing `BotEditShotDelay` 0.32-0.70 s), a visible peek window (~150-250 ms ideal for humans; bot
  should hold 0.4-0.9 s by tier), then reset.
- Peeking too long gets pre-fired; peeking too briefly sees nothing. Good players vary the peek and do
  not open the same window repeatedly without re-covering.

Sources:
- https://fortnite.jycsd.com/guides/building/editing-guide
- https://gamertagmythras.com/blog/fortnite/fortnite-edit-courses-guide
- https://fortnite3.com/guides/advanced-building-techniques
- https://flixboss.com/news/how-to-win-box-fights-in-fortnite

## 6. High ground and build fights

- 90s and side jumps are how players take height: wall in front, jump + floor, ramp, turn 90°, repeat.
  Double 90s add a side wall when being shot; cones/roofs protect from above.
- Height contest is a choice: good players take height when they have HP/mats and can see the opponent's
  ramp; they shoot the ramp out or box up when they do not.
- Protect while climbing (walls toward the shooter, roof/cone over head) rather than cranking in the open.
- When the opponent is building above, denying their climb with a cone/ramp break is often better than
  racing them straight up.

Sources:
- https://fortnite3.com/guides/advanced-building-techniques
- https://fortnite3.com/guides/piece-control-guide

## 7. Situational play / fight selection

- **Fight selection** is health/shield, height, materials, weapon matchup, teammate status, third-party
  risk, and storm timer — not just "enemy visible".
- When **low/critical**: box up, disengage, heal behind cover; only fight if cornered or the opponent is
  weaker/closer than escape is safe (existing `BotSurvival.MustFight` idea).
- When **ahead** (enemy low/shield broken/out of mats/height lost/you have spare mats): apply pressure —
  push, take walls, spray/AR pressure or finish with pickaxe at very close range if the enemy is nearly
  dead, DBNO, or reloading. Do not just box forever.
- Do not overcommit into third parties; heal and reset between fights in cover; respect the storm.
- Style/personality matters: aggressive/pusher, balanced, defensive/turtle, sniper/shotgunner. Same
  mechanics and same aim tier, different risk thresholds. Existing `StyleOf`/`Press` and `MustFight` are
  the right hooks.

Sources:
- https://gamertagmythras.com/blog/fortnite/fortnite-game-sense-guide
- https://gamertagmythras.com/blog/fortnite/fortnite-third-party-guide
- https://boosteria.org/guides/fortnite-fight-selection-guide-w-key-disengage

## 8. Human-like bot AI principles

- PvP lobby-fill bots should use the same mechanics/line-of-sight rules as players and receive no hidden
  stat, vision, or damage bonuses. Difficulty should come from behavior: reaction time, aim error/drift,
  decision speed, aggression, risk tolerance, build/edit competence, not inflated health/damage.
- Aim should have explicit error/miss rates, distance and movement penalties, target switching, and
  imperfect tracking. A pro should be capped below perfect (existing code caps hit chance at 0.92).
- Human reaction benchmarks: median simple visual reaction ~273 ms, skilled gamers ~215 ms, elite esports
  ~175 ms. Existing pro reaction floor (0.18-0.33 s) is in the right ballpark; keep floors, never zero.
- Bots need cover/peek logic, retreat under sustained fire, weapon-range selection, and handling for
  destructible cover. They should not see through walls (server LOS/trace checks already exist).
- Add deliberate imperfections for higher-tier mechanics: missed edits/wall takes, late reactions, tunnel
  vision, occasional over-peek; otherwise Hard/Pro bots feel like robots and every fight plays out the same.

Sources:
- https://gamebot.ai/blog/fps-shooter-game-ai-bots
- https://reactscore.com/blog/reaction-time-for-gaming
- https://www.abratabia.com/game-ai-npc/difficulty-balancing.php
- https://store.outrightcrm.com/blog/fortnite-bots

## 9. Practical 24.30 constraints from our own host

- 24.30 is Chapter 4 Season 2 (`Asteria_Terrain`); `ABuildingFoundation` POI markers are not usable, so
  town/POI data is derived from chests (`HotPois`).
- Server-side bots act through reflection/native calls, not real player input: building/edits are native
  `SpawnActorUnfinished`/`ReplaceBuildingActor` calls; movement is `CharacterMovement`/`AddMovementInput`;
  skydive/glider flags are replicated properties.
- Edit right now is whole-piece class replacement via `BotEditOwnPiece` using `PBWA_<prefix>_<Shape>_C`
  classes. Need to enumerate available shape classes on 24.30 to know which real edit looks are possible.
- Bot host has no player camera/input; "right-hand peek" must be approximated with position/rotation and
  the available edit piece classes. Keep expectations aligned with observable in-game result.
- Offline loopback backend, no external assets: all cosmetics/assets must come from the installed build
  or its asset registry; missing assets fall back cleanly.

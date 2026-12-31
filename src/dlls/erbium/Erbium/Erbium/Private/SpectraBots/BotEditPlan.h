#pragma once
// Syndicate edit plan: which opening a bot cuts in its own wall, how long it holds it, and how often it
// gets it wrong. Pure logic, no engine types (see Validation/bot-edit-plan-test.cpp).
//
// The research (docs/bots/research.md sections 4-5) says a competent player peeks like this:
//   * open the smallest opening that still lets a shot through, from the side of the wall that exposes
//     less body - the camera sits over the right shoulder, so a right-hand opening is the good peek,
//   * shoot inside a short window (roughly 0.15-0.25 s of exposure for a good player; bots are slower
//     on purpose), then re-cover before opening the same hole again,
//   * never open a window you do not own, and do not stand in the same readable hole every time.
//
// What 24.30 lets a server-side bot do is coarser than a real edit: `BotEditOwnPiece` replaces one of our
// own pieces with another `PBWA_*` class, so an "edit" is a whole-piece shape, not a per-tile cut. The
// pattern catalog below therefore describes what the integration layer can actually spawn, and the
// right-hand peek is approximated by the side the opening leaves open plus the stance the bot takes
// behind it (see `Stance`), not by a tile-level mesh edit. Nothing here claims otherwise.
//
// This module returns decisions only. It never edits, never moves a pawn and never grants an advantage:
// failure means the piece stays closed and the bot has to try again like anyone else.
#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>

namespace SyndicateEdit {

// Wall openings exist as whole-piece classes on 24.30; floor/roof/stair openings need their own piece
// classes and movement support, so they are deliberately not in the catalog yet.
enum class Pattern : uint8_t {
    Window,          // small window, the default mid-range peek
    RightHandWindow, // same opening, but the bot stands left of it so its right shoulder/edge is what shows
    Arch,            // wide arch: close range, shotguns, quick entry
    BrickWindow,     // the brick/metal variant of the window (when the wall class only offers that)
    Reset,           // close the opening again (our own piece edited back to solid)
    Count
};

constexpr int MaxShapes = 4;

struct Spec {
    const char* Name;
    const char* Shapes[MaxShapes]; // class suffixes tried in order, as BotEditOwnPiece does
    int   ShapeCount;
    float Window;    // seconds the opening may stay usable (peek + shot window)
    float Stance;    // lateral offset in units to stand behind the opening; negative = bot's left
    bool  Crouch;    // peek from a crouch (smaller profile, slower to leave)
    int   MinSkill;  // 0 bot, 1 easy, 2 medium, 3 hard, 4 pro-flagged advanced
    float BaseSuccess; // base chance the edit completes at that tier (before the per-tier table)
};

// Catalog. Distances/units are UE units (1 tile = 512).
inline const Spec& Get(Pattern P) {
    static const Spec Table[int(Pattern::Count)] = {
        // name              shapes                                                  n  window stance crouch skill success
        { "window",          { "WindowC", "Windows" },                               2,  .85f,   0.f,  false, 0, .90f },
        { "right-hand window", { "WindowC", "Windows" },                             2,  .85f, -70.f,  false, 2, .86f },
        { "arch",            { "ArchwayLarge", "Archway", "Door" },                  3,  .70f,   0.f,  false, 0, .93f },
        { "brick window",    { "BrickWindows", "WindowC", "Windows" },               3,  .85f,   0.f,  false, 1, .90f },
        { "reset",           { "Solid" },                                            1,  .0f,    0.f,  false, 0, .95f },
    };
    return Table[(std::min)(size_t(P), size_t(Pattern::Count) - 1)];
}

inline const char* Name(Pattern P) { return Get(P).Name; }

// Failure chance per tier: the gap between a competent bot and a clean player edit. Lower tiers miss the
// timing or the class often enough to be visible ("the edit did not take"), Hard occasionally, Pro rarely -
// never zero, so no tier looks like a machine.
inline float SuccessChance(int Skill, Pattern P, bool Fresh) {
    const Spec& S = Get(P);
    if (P == Pattern::Reset || P == Pattern::Arch) return S.BaseSuccess; // opening/resetting a big hole is easy
    float C = S.BaseSuccess;
    switch (std::clamp(Skill, 0, 4)) {
    case 0: C *= .62f; break;
    case 1: C *= .74f; break;
    case 2: C *= .86f; break;
    case 3: C *= .95f; break;
    default: C *= 1.f; break;
    }
    if (!Fresh) C -= .10f; // re-opening the same hole straight away is easier to fumble (and to pre-fire)
    return std::clamp(C, .05f, .99f);
}

// How long from the opening to the first shot. Mirrors BotEditShotDelay (Easy .70 s .. Pro .32 s) but adds
// the pattern's own weight: a wide arch is quicker to shoot through than a small window.
inline float ShotDelay(int Skill, Pattern P, float Roll) {
    const float Tier = Skill <= 0 ? .70f : Skill == 1 ? .52f : Skill == 2 ? .40f : .32f;
    const float Extra = P == Pattern::Arch ? -.04f : P == Pattern::RightHandWindow ? .03f : 0.f;
    return (std::max)(.15f, Tier + Extra - .06f + .12f * std::clamp(Roll, 0.f, 1.f));
}

// What the bot knows when it picks a pattern.
struct Snapshot {
    int   Skill = 2;
    float Distance = 1000.f;   // flat distance to the opponent
    bool  HasShotgun = false;   // a shotgun in the inventory
    bool  EnemyPreAiming = false; // the opponent is already holding our wall (pre-fire risk)
    bool  UnderFire = false;    // pressure right now: shorter, more careful peek
    int   PeeksThisFight = 0;
    Pattern Last = Pattern::Count; // Pattern::Count = no previous peek this fight
    int   SameStreak = 0;       // how many times in a row the last pattern was used
};

// Pick the opening. Small sample of player habits, in priority order:
//   1. never the same hole three times in a row - vary the side/shape or reset first,
//   2. close range with a shotgun: arch (fast entrance, shotgun spread does not need a small window),
//   3. hard/pro at close-mid range: the right-hand window, which exposes less of the body,
//   4. everything else: the plain window; brick windows when only that class family is listed.
// Returns Reset when the bot should re-cover instead of opening again (fresh threat, already covered).
inline Pattern Choose(const Snapshot& S, float Roll) {
    const bool Pro = S.Skill >= 3;
    if (S.SameStreak >= 3) return Pattern::Reset;                  // stop re-opening the same hole
    if (S.Distance < 700.f && S.HasShotgun) return Pattern::Arch;  // box-fight entrance
    if (Pro && S.Distance < 1500.f && S.PeeksThisFight > 0) return Pattern::RightHandWindow;
    if (S.EnemyPreAiming && Roll < (S.Skill >= 3 ? .35f : .18f)) return Pattern::Reset; // do not peek into pre-fire
    Pattern P = Pattern::Window;
    if (S.Last == Pattern::Window && S.SameStreak > 0) P = Roll < .5f ? Pattern::BrickWindow : Pattern::Arch;
    if (S.Skill < 2 && P == Pattern::BrickWindow) P = Pattern::Arch; // easy bots only know the two simple openings
    if (S.UnderFire && S.Skill < 3) P = Pattern::Window;             // under fire, keep the smallest hole
    return P;
}

// The chosen peek, ready for the integration layer to carry out.
struct Plan {
    Pattern P = Pattern::Reset;
    const char* Name = "reset";
    float Window = 0.f;      // seconds to keep the opening usable
    float Delay = .5f;       // seconds from opening to the first shot (aim/hand-off time)
    float Stance = 0.f;      // lateral offset to stand behind the opening (negative = bot's left)
    bool  Crouch = false;
    bool  Ok = false;        // false: this plan opens nothing, the bot should re-cover/fight from cover

    // Shapes as the edit path expects them.
    const char* const* Shapes() const { return Get(P).Shapes; }
    int ShapeCount() const { return Get(P).ShapeCount; }
};

inline Plan Make(const Snapshot& S, Pattern P, float Roll) {
    Plan R;
    R.P = P;
    R.Name = Name(P);
    if (P == Pattern::Reset) return R; // Ok stays false: nothing to open
    const Spec& Kind = Get(P);
    if (S.Skill < Kind.MinSkill) { R.P = Pattern::Window; R.Name = Name(Pattern::Window); }
    const float Window = Get(R.P).Window * (S.UnderFire ? .8f : 1.f) * (S.EnemyPreAiming ? .85f : 1.f);
    R.Window = std::clamp(Window, .40f, 1.10f);
    R.Delay = ShotDelay(S.Skill, R.P, Roll);
    R.Stance = Get(R.P).Stance;
    R.Crouch = Get(R.P).Crouch;
    R.Ok = true;
    return R;
}

// Convenience: choose and build in one call.
inline Plan Decide(const Snapshot& S, float Roll) {
    return Make(S, Choose(S, Roll), Roll);
}

// Did the edit actually take? Called with the pattern the bot attempted, its tier and one uniform roll.
inline bool Succeeds(int Skill, Pattern P, bool Fresh, float Roll) {
    return Roll < SuccessChance(Skill, P, Fresh);
}

} // namespace SyndicateEdit

#pragma once
// Syndicate combat context: is this fight worth pressing, trading, or breaking off? Pure logic, no engine
// types (see Validation/bot-combat-context-test.cpp).
//
// Research (docs/bots/research.md section 7): fight selection is health, shield, height, materials, weapon
// matchup, teammate state, third-party risk and the storm - not "an enemy is visible". When behind, a good
// player boxes, heals behind cover and only fights when cornered or when the opponent is worse off. When
// ahead, they press: take the wall or the height, spray while the opponent reloads or is weak, and finish a
// knocked or nearly-dead opponent at close range instead of staring at them from behind a wall.
//
// The rules that keep this honest:
//   * only what a player could know goes in. `EnemyVitals >= 0` means "I have hit markers / I just broke
//     their shield"; -1 means unknown and the score must not assume a wounded opponent.
//   * no stat changes. The score moves decisions (press, hold, peek or not), never damage, health or aim.
//   * personality stays where it already lives (`StyleOf(B).Press`), this layer only reads it as a bias.
#include <algorithm>
#include <cmath>
#include <cstdint>

namespace SyndicateCombatContext {

enum class Stance : uint8_t {
    Heal,     // badly hurt: break off, cover and heal before anything else
    Defend,   // behind the fight: hold cover, do not open peeks, look for a reset
    Even,     // trade from cover, reset every peek
    Pressure, // ahead: take wall/height, spray, close the gap
    Finish,   // they are knocked, nearly dead or reloading at close range: go end it
    Count
};

inline const char* StanceName(Stance S) {
    switch (S) {
    case Stance::Heal: return "heal";
    case Stance::Defend: return "defend";
    case Stance::Even: return "even";
    case Stance::Pressure: return "pressure";
    case Stance::Finish: return "finish";
    default: return "even";
    }
}

enum class Role : uint8_t { None, Shotgun, Smg, Rifle, Sniper, Pistol };

struct Tuning {
    bool  Enabled = true;
    float PressThreshold = .22f;   // advantage above this presses
    float DefendThreshold = -.22f; // advantage below this defends
    float FinishRange = 300.f;     // a knocked / nearly dead opponent inside this is a finisher
    float MinDwell = .6f;          // seconds a stance is held before it can change (no flicker)
    float MaxPressureTime = 14.f;  // after this long pressing, reassess (never a permanent rush)
    float PressureRecover = 3.f;   // ...and stay off pressing this long afterwards
    float ThirdPartyPenalty = .35f;// a nearby unrelated fight is a big reason to stop pressing
};

inline Tuning ForSkill(int Level) {
    Tuning T;
    switch (Level) {
    case 0: T.Enabled = false; break;
    case 1: T.PressThreshold = .42f; T.DefendThreshold = -.10f; T.MaxPressureTime = 8.f; break;   // timid
    case 3: T.PressThreshold = .16f; T.DefendThreshold = -.28f; T.MaxPressureTime = 16.f; break;  // confident
    case 4: T.PressThreshold = .12f; T.DefendThreshold = -.32f; T.MaxPressureTime = 18.f; break;
    default: break;
    }
    return T;
}

struct Snapshot {
    int   Skill = 2;
    float Health = 100.f, Shield = 0.f;   // ours
    float EnemyVitals = -1.f;             // theirs, -1 = unknown (never guessed)
    bool  EnemyVisible = false, EnemyDBNO = false, EnemyReloading = false;
    bool  EnemyHasHeight = false;         // they are meaningfully above us
    float Distance = 1e9f;
    float HeightDelta = 0.f;              // their Z - our Z
    int   Mats = 0;
    Role  Equipped = Role::None;
    bool  HasShotgun = false;
    bool  WeReloading = false;
    bool  ThirdPartyNear = false;         // an unrelated fight close by (they can be shot from behind too)
    bool  StormClosing = false;           // the zone forces a move: do not start a long fight
    bool  TeammateDown = false;
    float Press = 1.f;                    // StyleOf(B).Press: personality bias, not a stat
};

// Advantage in [-1, 1]. Positive means this fight is going our way. Every term is something the bot can
// actually perceive; unknown information contributes nothing.
inline float Advantage(const Snapshot& S) {
    float Score = 0.f;
    const float Vitals = std::clamp(S.Health + S.Shield, 0.f, 200.f);
    // Ours alone: half health or less is a real deficit, full 100/100 is neutral (not an advantage by itself).
    Score += (Vitals - 150.f) / 300.f;                       // +-0.5
    if (S.EnemyVitals >= 0.f) Score += (150.f - S.EnemyVitals) / 300.f; // wounded opponent helps
    if (S.EnemyDBNO) Score += .55f;
    if (S.EnemyReloading) Score += .12f;
    if (S.WeReloading) Score -= .15f;
    // Height: being under someone matters, being level does not help.
    if (S.HeightDelta > 200.f || S.EnemyHasHeight) Score -= .22f;
    else if (S.HeightDelta < -200.f) Score += .18f;
    // Materials: enough to fight with is neutral, running dry is a deficit.
    Score -= (std::max)(0.f, (60.f - float(S.Mats)) / 200.f);
    // Weapon matchup at this range: a shotgun inside its range is an edge, a sniper in your face is not.
    const float D = S.Distance;
    if (S.Equipped == Role::Shotgun) Score += D < 700.f ? .12f : D > 1600.f ? -.10f : 0.f;
    if (S.Equipped == Role::Sniper) Score += D > 2500.f ? .10f : D < 900.f ? -.18f : 0.f;
    if (S.Equipped == Role::Rifle || S.Equipped == Role::Smg) Score += (D > 700.f && D < 2600.f) ? .06f : 0.f;
    if (S.Equipped == Role::None) Score -= .25f;
    if (S.ThirdPartyNear) Score -= .35f;
    if (S.StormClosing) Score -= .20f;
    if (S.TeammateDown) Score -= .10f;
    return std::clamp(Score * std::clamp(S.Press, .25f, 2.f), -1.f, 1.f);
}

// Long-lived state: the stance, how long it has held, how long we have been pressing, and the cooldown
// after a long press. Stopping mid-press is what keeps a lobby from turning into 99 bots rushing the player.
struct Memory {
    Stance S = Stance::Even;
    float SinceChange = 0, PressureTime = 0, PressureCooldown = 0;
    float LastAdvantage = 0;
    unsigned Transitions = 0;
};

// The raw stance the score and the visible facts imply, before dwell/hysteresis.
inline Stance Raw(const Snapshot& S, const Tuning& T) {
    const float Score = Advantage(S);
    if (S.Health <= 40.f && S.Shield < 25.f && S.Distance > T.FinishRange) return Stance::Heal;
    if (S.EnemyDBNO && S.Distance <= T.FinishRange) return Stance::Finish;
    if (S.EnemyVisible && S.Distance <= T.FinishRange && S.EnemyVitals >= 0.f && S.EnemyVitals <= 30.f) return Stance::Finish;
    if (S.EnemyVisible && S.Distance <= T.FinishRange * 2.f && S.EnemyReloading && S.Health > 40.f && S.Equipped == Role::Shotgun)
        return Stance::Finish;
    if (Score >= T.PressThreshold && !S.StormClosing && !S.ThirdPartyNear) return Stance::Pressure;
    if (Score <= T.DefendThreshold) return Stance::Defend;
    return Stance::Even;
}

inline Stance Decide(Memory& M, const Snapshot& S, const Tuning& T, float DT) {
    if (!T.Enabled) { M.S = Stance::Even; return M.S; }
    M.SinceChange += DT;
    M.PressureCooldown = (std::max)(0.f, M.PressureCooldown - DT);
    M.LastAdvantage = Advantage(S);
    if (M.S == Stance::Pressure) M.PressureTime += DT;

    // A long press ends on its own, whatever the score still says: a bot that simply keeps winning must
    // still reset, heal or reposition, and a bot that is ahead is never allowed to rush forever.
    if (M.S == Stance::Pressure && M.PressureTime >= T.MaxPressureTime) {
        M.S = Stance::Even; M.SinceChange = 0; M.PressureTime = 0;
        M.PressureCooldown = T.PressureRecover; ++M.Transitions;
        return M.S;
    }

    Stance Want = Raw(S, T);
    if (Want == Stance::Pressure && M.PressureCooldown > 0) Want = Stance::Even; // cooling off after a press
    if (Want == M.S) return M.S;

    // Switching out of a stance needs the dwell time (no flicker on every damage tick); a heal or a
    // finisher is immediate, and the first decision of a fight is not made to wait.
    const bool May = M.SinceChange >= T.MinDwell || M.Transitions == 0 || Want == Stance::Heal || Want == Stance::Finish;
    if (!May) return M.S;
    M.S = Want; M.SinceChange = 0; M.PressureTime = 0; ++M.Transitions;
    return M.S;
}

// Decision helpers, so the integration layer reads as intent instead of score arithmetic.
inline bool Presses(Stance S) { return S == Stance::Pressure; }
inline bool Finishes(Stance S) { return S == Stance::Finish; }
inline bool HoldsCover(Stance S) { return S == Stance::Defend || S == Stance::Heal; }
// Should the bot open a peek at all in this stance? Defending and healing bots hold the cover they have.
inline bool MayPeek(Stance S) { return S != Stance::Defend && S != Stance::Heal; }
// Spray weapon preference while pressing a wounded/reloading opponent.
inline bool PrefersShotgun(Stance S, float Distance) { return (S == Stance::Finish || S == Stance::Pressure) && Distance < 820.f; }

} // namespace SyndicateCombatContext

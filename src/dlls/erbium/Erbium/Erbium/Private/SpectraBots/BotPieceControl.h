#pragma once
// Syndicate piece control: taking an opponent's wall back, and denying the piece they want next.
// Pure logic, no engine types (see Validation/bot-piece-control-test.cpp).
//
// Research (docs/bots/research.md section 4): whoever placed the piece between two players owns it, so
// piece control is a loop, not a trick - take the wall, hold it, take it back when they replace it, and
// deny the cone/floor that would let them take height. What a human brings to it is timing: break + place
// in roughly 0.15 s at the top level, slower and less reliable below it.
//
// The server side of this is already in the integration layer: a bot can pickaxe an enemy wall until it
// breaks (`HarvestBlockingWall`), place its own wall in the vacated slot and edit it (`UpdateWallTake`).
// What was missing was a reason to do it on an *intact* wall the bot is standing next to, a re-take when
// the opponent answers, and a fumble so it does not happen flawlessly at every tier.
//
// This module only decides. Every action it returns is carried out by the normal build/harvest paths, so
// a bot still needs materials, build range and line of sight like anyone else.
#include <algorithm>
#include <cmath>
#include <cstdint>

namespace SyndicatePieceControl {

enum class Move : uint8_t {
    None,       // nothing to do: fight on with what is there
    TakeWall,   // break the intact enemy wall in front of us and claim the slot
    RetakeWall, // they replaced the wall we just took: take it back once
    DenyFloor,  // floor above the opponent so they cannot ramp up into us
    Hold,       // keep the wall we own: do not open it just because they are close
    Count
};

inline const char* MoveName(Move M) {
    switch (M) {
    case Move::TakeWall: return "take-wall";
    case Move::RetakeWall: return "retake-wall";
    case Move::DenyFloor: return "deny-floor";
    case Move::Hold: return "hold";
    default: return "none";
    }
}

struct Tuning {
    bool  Enabled = true;
    int   MinSkill = 1;          // 0 = never, 1 easy .. 4 pro
    float TakeRange = 900.f;     // enemy wall this close (flat) is worth taking
    float TakeCooldown = 3.f;    // seconds between takes (same wall)
    float RetakeWindow = 6.f;    // a wall replaced this soon after we took it is a re-take, once
    float FumbleChance = .30f;   // chance the take is too slow / mis-timed and nothing comes of it
    int   MaxFails = 2;          // consecutive fumbles before the bot gives up on taking for a while
    float FailCooldown = 8.f;    // how long "for a while" lasts
    int   MinMats = 20;          // materials needed to place the replacement wall
    bool  DenyEnabled = true;    // floor deny (Medium+)
    float DenyRange = 700.f;
    float FloorAbove = 250.f;    // opponent this far below us: floor deny is meaningful
    float DenyCooldown = 6.f;
};

inline Tuning ForSkill(int Level) {
    Tuning T;
    switch (Level) {
    case 0: T.Enabled = false; break;
    case 1: T.TakeRange = 700.f; T.TakeCooldown = 4.5f; T.FumbleChance = .45f; T.DenyEnabled = false; T.MinMats = 30; break;
    case 3: T.TakeRange = 1200.f; T.TakeCooldown = 2.5f; T.FumbleChance = .15f; T.DenyCooldown = 5.f; break;
    case 4: T.TakeRange = 1400.f; T.TakeCooldown = 2.f; T.FumbleChance = .08f; T.DenyCooldown = 4.5f; break;
    default: break; // medium uses the defaults
    }
    if (!T.DenyEnabled) T.DenyEnabled = Level >= 2;
    return T;
}

// What the bot sees this decision.
struct Snapshot {
    int   Skill = 2;
    float Distance = 1e9f;      // flat distance to the opponent
    float HeightDelta = 0.f;    // opponent Z - our Z
    bool  EnemyVisible = false, UnderFire = false;
    bool  EnemyWallBetween = false; // one of their player-built solid walls blocks the line
    bool  OwnWallBetween = false;   // one of ours does
    bool  EnemyClimbing = false;    // they are ramping/rising toward us
    bool  BuildReady = false;       // build cooldown expired
    bool  BuildBlocked = false;     // mid-air / water / build backoff
    bool  Peeking = false;          // our own opening is open right now
    int   Mats = 0;
};

// Per-bot memory. Kept between decisions; the integration layer owns one instance per bot.
struct Memory {
    float TakeCooldown = 0, DenyCooldown = 0, SinceTake = 1e9f, FailUntil = 0;
    int   TakeFails = 0, Retakes = 0;
    Move  Last = Move::None;
};

struct Decision {
    Move   M = Move::None;
    bool   BlockFire = false;   // do not shoot while the take/deny is being carried out
    const char* Why = "";
};

inline Decision Decide(Memory& R, const Snapshot& S, const Tuning& T, float DT, float Roll) {
    Decision D;
    const bool Enabled = T.Enabled && S.Skill >= T.MinSkill;
    R.TakeCooldown = (std::max)(0.f, R.TakeCooldown - DT);
    R.DenyCooldown = (std::max)(0.f, R.DenyCooldown - DT);
    R.SinceTake += DT;
    if (R.FailUntil > 0) { R.FailUntil -= DT; if (R.FailUntil <= 0) { R.TakeFails = 0; R.Retakes = 0; } }
    if (!Enabled || S.Peeking || S.BuildBlocked) return D;

    const bool WantsTake = S.EnemyWallBetween && S.Distance <= T.TakeRange && S.Mats >= T.MinMats && S.BuildReady && R.TakeCooldown <= 0;
    if (WantsTake && R.TakeFails < T.MaxFails && R.FailUntil <= 0) {
        // A wall that came back within the re-take window is theirs answering our take: take it back once.
        const bool Retake = R.SinceTake < T.RetakeWindow && R.Retakes == 0;
        if (Roll < T.FumbleChance) {
            // Too slow, or the wall was re-enforced first: nothing happens, and the bot waits before trying again.
            if (++R.TakeFails >= T.MaxFails) R.FailUntil = T.FailCooldown;
            R.TakeCooldown = T.TakeCooldown;
            D.Why = "wall take fumbled: too slow to claim the slot";
            R.Last = Move::None;
            return D;
        }
        D.M = Retake ? Move::RetakeWall : Move::TakeWall;
        D.BlockFire = true;
        D.Why = Retake ? "retaking the wall they just replaced" : "taking their intact wall";
        R.TakeCooldown = T.TakeCooldown;
        R.Last = D.M;
        if (Retake) ++R.Retakes;
        return D;
    }
    // Our own wall is between us and them: hold it. Peeking is the peek plan's decision, not this one.
    if (S.OwnWallBetween && S.Distance <= T.TakeRange) {
        R.Last = Move::Hold;
        D.M = Move::Hold;
        D.Why = "holding the wall we own";
        return D;
    }
    // Floor deny: they are below us and close, so deny the ramp they would use to come up.
    if (T.DenyEnabled && !S.OwnWallBetween && S.HeightDelta < -T.FloorAbove && S.Distance <= T.DenyRange && !S.EnemyWallBetween &&
        S.Mats >= T.MinMats && R.DenyCooldown <= 0) {
        R.DenyCooldown = T.DenyCooldown;
        R.Last = Move::DenyFloor;
        D.M = Move::DenyFloor;
        D.BlockFire = true;
        D.Why = "floor deny above the opponent";
        return D;
    }
    R.Last = Move::None;
    return D;
}

// A take that broke the wall and claimed the slot starts the re-take clock.
inline void Report(Memory& R, Move M, bool Ok) {
    if (M == Move::TakeWall) {          // a fresh take starts the re-take window and clears the counters
        if (Ok) { R.SinceTake = 0.f; R.TakeFails = 0; R.Retakes = 0; }
    } else if (M == Move::RetakeWall) { // the retake is spent, so they cannot chain it
        if (Ok) { R.SinceTake = 0.f; R.TakeFails = 0; }
    }
    R.Last = M;
}

} // namespace SyndicatePieceControl

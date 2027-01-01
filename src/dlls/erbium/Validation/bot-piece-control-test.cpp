// Unit tests for piece control (docs/bots/research.md section 4, implementation in
// SpectraBots/BotPieceControl.h). Build and run from an x64 MSVC prompt:
//   cl /EHsc /std:c++17 /I ..\Erbium\Erbium\Private\SpectraBots bot-piece-control-test.cpp /Fe:bot-piece-control-test.exe && bot-piece-control-test.exe
#include "BotPieceControl.h"
#include <cstdio>

static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %d %s\n", __LINE__, msg); ++Failures; } } while (0)

using namespace SyndicatePieceControl;

static Snapshot Wall(float Distance, int Skill) {
    Snapshot S;
    S.Skill = Skill; S.Distance = Distance; S.EnemyVisible = true;
    S.EnemyWallBetween = true; S.BuildReady = true; S.Mats = 200;
    return S;
}

int main() {
    // Tier 0 never takes walls; the others do, and better tiers reach further and fumble less.
    {
        Memory M; Tuning T0 = ForSkill(0);
        CHECK(!T0.Enabled, "bot tier does no piece control");
        Decision D = Decide(M, Wall(400.f, 0), T0, .1f, .5f);
        CHECK(D.M == Move::None, "tier 0 leaves the wall alone");
    }
    CHECK(ForSkill(1).FumbleChance > ForSkill(2).FumbleChance && ForSkill(2).FumbleChance > ForSkill(3).FumbleChance
          && ForSkill(3).FumbleChance > ForSkill(4).FumbleChance, "fumble chance falls with tier");
    CHECK(ForSkill(4).TakeRange > ForSkill(1).TakeRange, "better tiers take from further out");

    // A clean take: the wall in front, in range, with materials.
    {
        Memory M; Tuning T = ForSkill(3);
        Decision D = Decide(M, Wall(900.f, 3), T, .1f, .5f);
        CHECK(D.M == Move::TakeWall, "hard bot takes the intact enemy wall");
        CHECK(D.BlockFire, "the take blocks fire this tick");
        // Cooldown: no immediate second take.
        Decision Again = Decide(M, Wall(900.f, 3), T, .1f, .5f);
        CHECK(Again.M == Move::None, "no take spam: cooldown after an attempt");
        // ...until the cooldown runs out (the first take after it re-arms the cooldown again).
        bool Took = false;
        for (int I = 0; I < 40 && !Took; ++I) Took = Decide(M, Wall(900.f, 3), T, .1f, .5f).M == Move::TakeWall;
        CHECK(Took, "take again after the cooldown");
    }
    // Out of range / no materials / build not ready / blocked: no take.
    {
        Memory M; Tuning T = ForSkill(2);
        CHECK(Decide(M, Wall(1500.f, 2), T, .1f, .5f).M == Move::None, "too far to take");
        Snapshot S = Wall(700.f, 2); S.Mats = 5;
        CHECK(Decide(M, S, T, .1f, .5f).M == Move::None, "no materials for the replacement wall");
        S = Wall(700.f, 2); S.BuildReady = false;
        CHECK(Decide(M, S, T, .1f, .5f).M == Move::None, "build cooldown blocks the take");
        S = Wall(700.f, 2); S.BuildBlocked = true;
        CHECK(Decide(M, S, T, .1f, .5f).M == Move::None, "cannot build here: no take");
        S = Wall(700.f, 2); S.Peeking = true;
        CHECK(Decide(M, S, T, .1f, .5f).M == Move::None, "never take a wall while our own opening is open");
    }
    // Re-take: they answered our take within the window, so take it back once, then stop.
    {
        Memory M; Tuning T = ForSkill(3);
        Decide(M, Wall(600.f, 3), T, .1f, .5f);            // take
        Report(M, Move::TakeWall, true);                    // it worked, they answer straight away
        Move Seen = Move::None;
        bool SawCooldown = false;
        for (int I = 0; I < 30 && Seen == Move::None; ++I) {
            const Move Now = Decide(M, Wall(600.f, 3), T, .1f, .5f).M;
            if (Now == Move::None) SawCooldown = true; else Seen = Now;
        }
        CHECK(SawCooldown, "cooldown blocks an instant retake");
        CHECK(Seen == Move::RetakeWall, "a wall replaced right after our take is a retake");
        Report(M, Move::RetakeWall, true);
        Move After = Move::None;
        for (int I = 0; I < 30 && After == Move::None; ++I) After = Decide(M, Wall(600.f, 3), T, .1f, .5f).M;
        CHECK(After != Move::RetakeWall, "only one retake, not a loop");
    }
    // Holding our own wall: hold, never take, and do not floor-deny through it.
    {
        Memory M; Tuning T = ForSkill(3);
        Snapshot S = Wall(600.f, 3); S.EnemyWallBetween = false; S.OwnWallBetween = true;
        Decision D = Decide(M, S, T, .1f, .5f);
        CHECK(D.M == Move::Hold, "hold the wall we own");
    }
    // Floor deny: opponent below us and close, no wall in between, Medium+ only.
    {
        Memory M; Tuning T = ForSkill(3);
        Snapshot S; S.Skill = 3; S.Distance = 500.f; S.HeightDelta = -400.f; S.BuildReady = true; S.Mats = 100;
        Decision D = Decide(M, S, T, .1f, .5f);
        CHECK(D.M == Move::DenyFloor, "floor deny above an opponent below us");
        CHECK(D.BlockFire, "the deny blocks fire this tick");
        CHECK(Decide(M, S, T, .1f, .5f).M != Move::DenyFloor, "deny has its own cooldown");
        Snapshot Low = S; Low.Skill = 1; Low.HeightDelta = -400.f;
        CHECK(Decide(M, Low, ForSkill(1), .1f, .5f).M == Move::None, "easy tier does not floor deny");
    }
    // Fumbles are bounded: after MaxFails the bot stops trying and cools off.
    {
        Memory M; Tuning T = ForSkill(3);
        int None = 0;
        for (int I = 0; I < 60; ++I) {
            Tuning W = T; W.FumbleChance = 1.f; // always fumble
            if (Decide(M, Wall(600.f, 3), W, .1f, .5f).M == Move::None) ++None;
        }
        CHECK(M.TakeFails >= T.MaxFails, "fumbles are counted");
        CHECK(None == 60, "a bot that keeps fumbling never reports a take");
    }

    std::printf(Failures ? "bot-piece-control-test FAIL (%d)\n" : "bot-piece-control-test PASS\n", Failures);
    return Failures ? 1 : 0;
}

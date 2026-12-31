// Unit tests for the combat context (docs/bots/research.md section 7, implementation in
// SpectraBots/BotCombatContext.h). Build and run from an x64 MSVC prompt:
//   cl /EHsc /std:c++17 /I ..\Erbium\Erbium\Private\SpectraBots bot-combat-context-test.cpp /Fe:bot-combat-context-test.exe && bot-combat-context-test.exe
#include "BotCombatContext.h"
#include <cstdio>
#include <string>

static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %d %s\n", __LINE__, msg); ++Failures; } } while (0)

using namespace SyndicateCombatContext;

static Snapshot Healthy() {
    Snapshot S;
    S.Skill = 3; S.Health = 100; S.Shield = 100; S.Mats = 300;
    S.EnemyVisible = true; S.Distance = 1200.f; S.Equipped = Role::Rifle;
    return S;
}

int main() {
    // Advantage: symmetric around a full-health, full-shield, no-information fight.
    {
        Snapshot S = Healthy();
        const float Neutral = Advantage(S);
        CHECK(Neutral > -.1f && Neutral < .25f, "a full-health fight is roughly even");
        S.EnemyVitals = 40;
        CHECK(Advantage(S) > Neutral, "a wounded opponent is an advantage");
        S.EnemyVitals = -1;
        CHECK(Advantage(S) == Neutral, "unknown enemy health never helps");
        S.EnemyVitals = 180;
        CHECK(Advantage(S) < Neutral, "a healthier opponent is a deficit");
    }
    // Unknown versus known enemy health must not behave the same: no invented knowledge.
    {
        Snapshot S = Healthy(); S.EnemyVitals = -1; const float Unknown = Advantage(S);
        S.EnemyVitals = 200; const float Known = Advantage(S);
        CHECK(Known < Unknown, "not seeing a kill does not make the enemy look weak");
    }
    // Height, materials, third party and storm all move the score the right way.
    {
        Snapshot S = Healthy();
        const float Base = Advantage(S);
        S.HeightDelta = 400.f; S.EnemyHasHeight = true;
        CHECK(Advantage(S) < Base, "being under an opponent costs");
        S = Healthy(); S.HeightDelta = -400.f;
        CHECK(Advantage(S) > Base, "having height helps");
        S = Healthy(); S.Mats = 0;
        CHECK(Advantage(S) < Base, "no materials to fight with costs");
        S = Healthy(); S.ThirdPartyNear = true;
        CHECK(Advantage(S) < Base, "a nearby third fight costs");
        S = Healthy(); S.StormClosing = true;
        CHECK(Advantage(S) < Base, "a closing zone costs");
        S = Healthy(); S.WeReloading = true;
        CHECK(Advantage(S) < Base, "reloading during a fight costs");
    }
    // Weapon matchup: shotgun inside its range helps, out of it costs; sniper at range helps.
    {
        Snapshot S = Healthy(); S.Equipped = Role::Shotgun; S.Distance = 400.f;
        const float Close = Advantage(S);
        S.Distance = 2200.f;
        CHECK(Close > Advantage(S), "a shotgun at range is a matchup deficit");
        S = Healthy(); S.Equipped = Role::Sniper; S.Distance = 4000.f;
        const float Far = Advantage(S);
        S.Distance = 500.f;
        CHECK(Far > Advantage(S), "a sniper in your face is a mismatch");
        S = Healthy(); S.Equipped = Role::None;
        CHECK(Advantage(S) < Advantage(Healthy()), "no weapon at all is the worst case");
    }
    // Personality bias only amplifies, it never invents an advantage.
    {
        Snapshot S = Healthy(); S.EnemyVitals = 60;
        Snapshot Passive = S; Passive.Press = .4f;
        Snapshot Aggressive = S; Aggressive.Press = 1.6f;
        CHECK(Advantage(Aggressive) > Advantage(Passive), "an aggressive style reads the same fight as more winnable");
        CHECK(Advantage(Passive) <= 1.f && Advantage(Aggressive) >= -1.f, "score stays bounded");
    }
    // Stances: heal when badly hurt, finish when the opponent is finished, press when clearly ahead.
    {
        Memory M; Tuning T = ForSkill(3);
        Snapshot S = Healthy(); S.Health = 25; S.Shield = 0; S.Distance = 1200.f;
        CHECK(Decide(M, S, T, .1f) == Stance::Heal, "low health with a distant opponent: heal first");
        M = Memory{}; S = Healthy(); S.EnemyDBNO = true; S.Distance = 200.f;
        CHECK(Decide(M, S, T, .1f) == Stance::Finish, "a knocked opponent next to us gets finished");
        M = Memory{}; S = Healthy(); S.EnemyVitals = 20; S.Distance = 250.f;
        CHECK(Decide(M, S, T, .1f) == Stance::Finish, "a nearly dead opponent inside finisher range gets finished");
        M = Memory{}; S = Healthy(); S.EnemyVitals = 150; S.Mats = 0; S.HeightDelta = 400.f; S.EnemyHasHeight = true;
        Decide(M, S, T, .1f);
        CHECK(M.S == Stance::Defend, "out of mats, under height: defend");
        M = Memory{}; S = Healthy(); S.EnemyVitals = 60; S.HeightDelta = -350.f; S.Mats = 400; S.Equipped = Role::Shotgun; S.Distance = 600.f;
        Decide(M, S, T, .1f);
        CHECK(M.S == Stance::Pressure, "clearly ahead: press");
    }
    // Dwell: a fresh flip back and forth does not flicker stances.
    {
        Memory M; Tuning T = ForSkill(2); T.MinDwell = 1.f;
        Snapshot Ahead = Healthy(); Ahead.EnemyVitals = 60; Ahead.HeightDelta = -400.f; Ahead.Mats = 400; Ahead.Equipped = Role::Shotgun; Ahead.Distance = 500.f;
        Snapshot Behind = Ahead; Behind.EnemyVitals = 190; Behind.HeightDelta = 400.f; Behind.EnemyHasHeight = true; Behind.Mats = 0;
        Decide(M, Ahead, T, .1f);
        const Stance First = M.S;
        Decide(M, Behind, T, .1f);
        CHECK(M.S == First, "no stance flip inside the dwell time");
        for (int I = 0; I < 20; ++I) Decide(M, Behind, T, .1f);
        CHECK(M.S == Stance::Defend, "after the dwell it flips");
    }
    // Long presses end on their own and stay off for a while: no permanent rush, no terminator lobbies.
    {
        Memory M; Tuning T = ForSkill(3); T.MinDwell = 0.f; T.MaxPressureTime = 2.f; T.PressureRecover = 5.f;
        Snapshot S = Healthy(); S.EnemyVitals = 60; S.HeightDelta = -400.f; S.Mats = 400; S.Equipped = Role::Shotgun; S.Distance = 500.f;
        Stance Seen = Stance::Even; float Pressed = 0.f;
        for (int I = 0; I < 300; ++I) { Seen = Decide(M, S, T, .1f); if (Seen == Stance::Pressure) Pressed += .1f; }
        CHECK(Pressed > 0.f, "the bot pressed at some point");
        CHECK(Pressed < 29.f, "pressing is bounded, not permanent");
        CHECK(M.Transitions > 1, "pressure cycles instead of latching");
    }
    // Tier behaviour: easy bots press far less readily than a pro for the same fight.
    {
        Snapshot S = Healthy(); S.EnemyVitals = 90; S.HeightDelta = -250.f; S.Mats = 300; S.Equipped = Role::Shotgun; S.Distance = 550.f;
        Memory Easy, Pro;
        const Stance ES = Decide(Easy, S, ForSkill(1), .1f);
        const Stance PS = Decide(Pro, S, ForSkill(4), .1f);
        CHECK(ES != Stance::Pressure || PS == Stance::Pressure, "pro presses at least as readily as easy");
    }
    // Gate level: tier 0 never leaves the neutral stance.
    {
        Memory M; Snapshot S = Healthy(); S.EnemyDBNO = true; S.Distance = 100.f;
        CHECK(Decide(M, S, ForSkill(0), .1f) == Stance::Even, "bot tier has no context layer");
    }
    // Helper predicates match the stance names the integration logs.
    CHECK(Presses(Stance::Pressure) && !Presses(Stance::Even), "presses");
    CHECK(Finishes(Stance::Finish) && !Finishes(Stance::Pressure), "finishes");
    CHECK(HoldsCover(Stance::Defend) && HoldsCover(Stance::Heal) && !HoldsCover(Stance::Even), "holds cover");
    CHECK(MayPeek(Stance::Even) && MayPeek(Stance::Pressure) && !MayPeek(Stance::Defend) && !MayPeek(Stance::Heal), "peek gate");
    CHECK(PrefersShotgun(Stance::Finish, 400.f) && !PrefersShotgun(Stance::Even, 400.f) && !PrefersShotgun(Stance::Finish, 1500.f), "shotgun preference");
    CHECK(std::string(StanceName(Stance::Finish)) == "finish", "stance names for the log");

    std::printf(Failures ? "bot-combat-context-test FAIL (%d)\n" : "bot-combat-context-test PASS\n", Failures);
    return Failures ? 1 : 0;
}

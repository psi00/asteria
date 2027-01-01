// Unit tests for the edit-peek plan (docs/bots/research.md sections 4-5, implementation in
// SpectraBots/BotEditPlan.h). Build and run from an x64 MSVC prompt:
//   cl /EHsc /std:c++17 /I ..\Erbium\Erbium\Private\SpectraBots bot-edit-plan-test.cpp /Fe:bot-edit-plan-test.exe && bot-edit-plan-test.exe
#include "BotEditPlan.h"
#include <cstdio>
#include <string>

static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %d %s\n", __LINE__, msg); ++Failures; } } while (0)

int main() {
    using namespace SyndicateEdit;

    // Catalog: every pattern has a name and, bar the reset, a shape list to try.
    for (int I = 0; I < int(Pattern::Count); ++I) {
        const auto& S = Get(Pattern(I));
        CHECK(S.Name && *S.Name, "pattern has a name");
        CHECK(S.ShapeCount > 0 && S.ShapeCount <= MaxShapes, "shape count in range");
        CHECK(S.Shapes[0] != nullptr, "first shape present");
    }
    CHECK(std::string(Name(Pattern::RightHandWindow)) == "right-hand window", "right-hand name");
    CHECK(std::string(Get(Pattern::Reset).Shapes[0]) == "Solid", "reset is our own solid wall");

    // Pattern choice follows the player habits, in order.
    Snapshot S;
    S.Skill = 3; S.Distance = 500.f; S.HasShotgun = true;
    CHECK(Choose(S, .5f) == Pattern::Arch, "close range with a shotgun: arch into the box fight");
    S.Distance = 1100.f; S.HasShotgun = false; S.PeeksThisFight = 1;
    CHECK(Choose(S, .5f) == Pattern::RightHandWindow, "hard, mid range, already peeked: right-hand window");
    S.Skill = 1;
    CHECK(Choose(S, .5f) == Pattern::Window, "easy bots only cut the plain window");
    S.Skill = 3; S.SameStreak = 3;
    CHECK(Choose(S, .5f) == Pattern::Reset, "never the same hole three times in a row");
    S.SameStreak = 0; S.PeeksThisFight = 0; S.EnemyPreAiming = true;
    CHECK(Choose(S, .05f) == Pattern::Reset, "do not peek into a pre-aimed wall at a low roll");
    CHECK(Choose(S, .90f) != Pattern::Reset, "but a confident bot still peeks");
    S.EnemyPreAiming = false; S.Last = Pattern::Window; S.SameStreak = 1;
    CHECK(Choose(S, .2f) == Pattern::BrickWindow, "a repeat peeks a different opening");
    S.Skill = 0; S.Last = Pattern::Window; S.SameStreak = 1;
    CHECK(Choose(S, .2f) != Pattern::BrickWindow, "beginner tier has only the two simple openings");

    // Fumble chance: ordered by tier, never certain, and worse when re-opening the same hole.
    const float Easy = SuccessChance(1, Pattern::Window, true), Med = SuccessChance(2, Pattern::Window, true);
    const float Hard = SuccessChance(3, Pattern::Window, true), Pro = SuccessChance(4, Pattern::Window, true);
    CHECK(Easy < Med && Med < Hard && Hard < Pro, "edit success rises with tier");
    CHECK(Pro < 1.f && Easy > .05f, "no tier edits perfectly or hopelessly");
    CHECK(SuccessChance(3, Pattern::Window, false) < Hard, "re-opening the same hole is easier to fumble");
    CHECK(SuccessChance(0, Pattern::Arch, true) > SuccessChance(0, Pattern::Window, true), "a wide arch is easier to cut");

    // Hand-off time stays inside the human band the rest of the stack already uses.
    for (int Skill = 0; Skill <= 4; ++Skill)
        for (float Roll : {0.f, .5f, .99f}) {
            const float D = ShotDelay(Skill, Pattern::Window, Roll);
            CHECK(D >= .15f && D <= .85f, "edit hand-off delay is human-scale");
            const float A = ShotDelay(Skill, Pattern::Arch, Roll);
            CHECK(A < D, "the arch is quicker to shoot through than a window");
        }
    CHECK(ShotDelay(0, Pattern::Window, .5f) > ShotDelay(4, Pattern::Window, .5f), "easy tiers are slower");

    // Make(): a usable plan, clamped window, and no plan at all for a reset.
    Plan R = Make(S, Pattern::Reset, .5f);
    CHECK(!R.Ok && R.Window == 0.f, "reset opens nothing");
    S.Skill = 3; S.Distance = 1000.f; S.UnderFire = true; S.EnemyPreAiming = true;
    Plan P = Make(S, Pattern::RightHandWindow, .5f);
    CHECK(P.Ok, "a peek plan is usable");
    CHECK(P.Window >= .40f && P.Window <= 1.10f, "peek window clamped to a human exposure");
    CHECK(P.Stance < 0.f, "right-hand peek stands off to one side of the opening");
    CHECK(P.ShapeCount() == 2 && P.Shapes()[0], "shapes exposed to the edit path");
    S.Skill = 1;
    Plan Low = Make(S, Pattern::RightHandWindow, .5f);
    CHECK(std::string(Low.Name) == "window", "a pattern above the bot's tier falls back to the window");

    // Decide() is deterministic for the same input and roll.
    Snapshot D; D.Skill = 3; D.Distance = 1200.f;
    CHECK(Decide(D, .42f).P == Decide(D, .42f).P, "same roll, same plan");

    // Succeeds() boundary.
    CHECK(Succeeds(4, Pattern::Window, true, .0f), "a perfect roll edits");
    CHECK(!Succeeds(0, Pattern::Window, false, .99f), "the worst case fumbles");

    std::printf(Failures ? "bot-edit-plan-test FAIL (%d)\n" : "bot-edit-plan-test PASS\n", Failures);
    return Failures ? 1 : 0;
}

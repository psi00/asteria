// Unit tests for the harvest yield / weak-point rules (docs/bots/research.md section 3,
// implementation in SpectraBots/BotSustain.h). Build and run from an x64 MSVC prompt:
//   cl /EHsc /std:c++17 /I ..\Erbium\Erbium\Private\SpectraBots bot-farm-yield-test.cpp /Fe:bot-farm-yield-test.exe && bot-farm-yield-test.exe
#include "BotSustain.h"
#include <cstdio>

static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %d %s\n", __LINE__, msg); ++Failures; } } while (0)

using namespace SyndicateSustain;

int main() {
    // Weak points pay more than a plain swing, for every material.
    for (Mat K : { Mat::Wood, Mat::Stone, Mat::Metal }) {
        const int Plain = HarvestYield(K, 250.f, false);
        const int Weak = HarvestYield(K, 250.f, true);
        CHECK(Weak > Plain, "a weak-point hit pays more");
        CHECK(Plain >= 3 && Weak <= 30, "yields stay in a believable band");
    }
    // Wood pays most per hit, metal least: that is why players farm wood first.
    CHECK(HarvestYield(Mat::Wood, 250.f, false) > HarvestYield(Mat::Stone, 250.f, false), "wood over stone");
    CHECK(HarvestYield(Mat::Stone, 250.f, false) >= HarvestYield(Mat::Metal, 250.f, false), "stone over metal");

    // Big props pay more per hit than small ones, and an unknown size is neutral rather than zero.
    CHECK(HarvestYield(Mat::Wood, 900.f, false) > HarvestYield(Mat::Wood, 120.f, false), "a big tree beats a fence");
    CHECK(HarvestYield(Mat::Wood, 0.f, false) > 0, "unknown health still gives a normal swing");
    CHECK(HarvestYield(Mat::Wood, 0.f, false) == HarvestYield(Mat::Wood, 250.f, false), "unknown size is the default");

    // Weak-point chance rises with tier, never reaches certainty, and never goes to zero.
    const float Tiers[] = { WeakPointChance(0), WeakPointChance(1), WeakPointChance(2), WeakPointChance(3), WeakPointChance(4) };
    for (int I = 1; I < 5; ++I) CHECK(Tiers[I] > Tiers[I - 1], "weak points get more frequent with tier");
    CHECK(Tiers[4] < 1.f, "even a pro misses the circle sometimes");
    CHECK(Tiers[0] > 0.f, "even the worst tier lands in it sometimes");
    CHECK(WeakPointChance(-3) == WeakPointChance(0) && WeakPointChance(99) == WeakPointChance(4), "skill is clamped");

    // Farm targets are untouched by this change: the caps still come from the existing tuning.
    Tuning T;
    Materials M{ 0, 0, 0 };
    bool Farming = false;
    CHECK(WantFarm(M, Farming, false, false, 1e9f, true, T), "an empty bot still wants to farm");
    M = { 999, 999, 999 };
    CHECK(!WantFarm(M, Farming, false, false, 1e9f, true, T), "and stops at the material cap");

    std::printf(Failures ? "bot-farm-yield-test FAIL (%d)\n" : "bot-farm-yield-test PASS\n", Failures);
    return Failures ? 1 : 0;
}

// Unit tests for the Phase 0 bot metrics counters (docs/bots/plan.md).
// Build and run from an x64 MSVC prompt:
//   cl /EHsc /std:c++17 /I ..\Erbium\Erbium\Private\SpectraBots bot-metrics-test.cpp /Fe:bot-metrics-test.exe && bot-metrics-test.exe
#include "BotMetrics.h"
#include <cassert>
#include <cstdio>
using namespace SyndicateMetrics;
int main(){
    Counters C;
    C.Line("skydive: dive<70% from 9000 up, pitch -60, speed x1.20, straight path\n");
    C.Line("loot: opened chest through server loot system\n");
    C.Line("loot: temporarily skipping unreachable target\n");
    C.Line("loot: standing still near target for 7 s, skipping it\n");
    C.Line("farm: done (wood=420 stone=300 metal=310)\n");
    C.Line("wall take: placed owned wall in vacated slot\n");
    C.Line("wall take: native placement denied; opponent retains slot\n");
    C.Line("edit: arch peek -> PBWA_W1_ArchwayLarge_C\n");
    C.Line("edit: no native class for window peek, using fallback\n");
    C.Line("combat: boxed up after taking fire\n");
    C.Line("escaping to safe spot\n");
    C.Line("combat: walled toward shooter, fighting back\n");
    C.Line("melee: pickaxe hit for 13 (down)\n");
    C.Line("elimination: credited=1 remaining=42 roster=1\n");
    C.Line("bot status: name=x landed=1\n");
    C.Observe(Kind::Landed,180.0); C.Observe(Kind::Landed,220.0);
    C.Observe(Kind::Armed,8.0); C.Observe(Kind::Armed,12.0);
    assert(C.Of(Kind::Skydive)==1); assert(C.Of(Kind::Chest)==1);
    assert(C.Of(Kind::LootGiveUp)==1); assert(C.Of(Kind::LootStall)==1);
    assert(C.Of(Kind::FarmDone)==1); assert(C.Of(Kind::FarmSwing)==0);
    assert(C.Of(Kind::WallTakeOk)==1 && C.Of(Kind::WallTakeDenied)==1 && C.Of(Kind::WallTakeTry)==2);
    assert(C.Of(Kind::EditOk)==1 && C.Of(Kind::EditFail)==1);
    assert(C.Of(Kind::BoxUp)==1 && C.Of(Kind::Flee)==1 && C.Of(Kind::Pressure)==1 && C.Of(Kind::Melee)==1 && C.Of(Kind::Kill)==1);
    assert(C.Of(Kind::Landed)==2 && C.Mean(Kind::Landed)==200.0);
    assert(C.Of(Kind::Armed)==2 && C.Mean(Kind::Armed)==10.0);
    auto S=C.Summary(2); std::printf("%s",S.c_str());
    assert(S.find("wallTake=1/2 (50%)")!=std::string::npos);
    assert(S.find("firstGun=10.0s")!=std::string::npos);
    Counters Z; assert(Z.Summary(0).find("bots=0")!=std::string::npos); // no division by zero
    std::printf("metrics-test PASS\n"); return 0;
}

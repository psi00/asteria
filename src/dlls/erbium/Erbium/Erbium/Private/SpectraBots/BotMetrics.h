#pragma once
// Syndicate bot metrics: the Phase 0 baseline (docs/bots/plan.md) - what the bots actually do in a match,
// in one place, so every later behaviour change can be measured instead of argued about.
//
// Two inputs, both cheap:
//   Line(Text)          every line the bot log already receives is classified into a counter
//                       ("edit: ", "wall take: ", "farm: ", "loot: gave up", "combat: boxed up", ...),
//                       so no new log spam is needed to get the counts.
//   Observe(Kind,Value) direct numeric observations the caller already has (seconds from landing to a
//                       gun, landing miss distance), which are summed and averaged here.
//
// Pure logic, no engine types: the integration header owns one Counters instance, feeds it, and prints
// Summary() as a single "bot metrics:" line. Counters are per match; nothing here changes bot behaviour.
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>

namespace SyndicateMetrics {

enum class Kind : uint8_t {
    Skydive,      // skydive style rolled
    Glider,       // glider opened
    Landed,       // touched down (generated only through Observe)
    Armed,        // first gun in hand after landing (generated only through Observe)
    Chest,        // chest opened
    GunPickup,    // world gun picked up
    LootStall,    // stood still next to a loot target
    LootGiveUp,   // unreachable loot target abandoned
    FarmSwing,    // harvest swing on a map prop
    WeakPoint,    // harvest swing that landed on the weak point
    FarmDone,     // stopped farming (target reached)
    WallTakeTry,  // wall take started (break/claim attempt)
    WallTakeOk,   // own wall claimed in the enemy slot
    WallTakeDenied, // native placement refused
    EditOk,       // own piece edited open
    EditFail,     // no class / refused edit
    BoxUp,        // boxed up after taking fire
    Flee,         // fled / escaped to a safe spot
    Pressure,     // pushed a fight back
    Melee,        // pickaxe hit on a player
    Kill,         // credited elimination (bot or human victim)
    Count
};

// Value-carrying kinds: C = count, Sum = total of the observed values (seconds, units, ...).
struct Counters {
    unsigned C[int(Kind::Count)] = {};
    double   Sum[int(Kind::Count)] = {};

    void Add(Kind K, unsigned N = 1) { C[int(K)] += N; }
    void Observe(Kind K, double Value) { ++C[int(K)]; Sum[int(K)] += Value; }
    unsigned Of(Kind K) const { return C[int(K)]; }
    double Mean(Kind K) const { return C[int(K)] ? Sum[int(K)] / double(C[int(K)]) : 0.0; }
    unsigned Total() const { unsigned N = 0; for (unsigned I = 0; I < unsigned(Kind::Count); ++I) N += C[I]; return N; }

    // Classify one bot-log line. Deliberately literal: these are the strings the integration layer and the
    // helper modules already write. A line that matches nothing is ignored, never guessed at.
    void Line(const char* T) {
        if (!T || !*T) return;
        auto Has = [&](const char* W) { return std::strstr(T, W) != nullptr; };
        if (Has("skydive: "))            { Add(Kind::Skydive); return; }
        if (Has("glider: "))             { Add(Kind::Glider); return; }
        if (Has("loot: opened chest"))   { Add(Kind::Chest); return; }
        if (Has("standing still near target")) { Add(Kind::LootStall); return; }
        if (Has("temporarily skipping unreachable target") || Has("loot: gave up")) { Add(Kind::LootGiveUp); return; }
        if (Has("farm: swing"))          { Add(Kind::FarmSwing); return; }
        if (Has("farm: weak point"))     { Add(Kind::WeakPoint); return; }
        if (Has("farm: done"))           { Add(Kind::FarmDone); return; }
        // A wall take is only ever logged by its outcome, so both outcomes also count as one attempt.
        if (Has("wall take: placed owned wall") || Has("wall take: placed")) { Add(Kind::WallTakeOk); Add(Kind::WallTakeTry); return; }
        if (Has("wall take: native placement denied")) { Add(Kind::WallTakeDenied); Add(Kind::WallTakeTry); return; }
        if (Has("edit: no native class") || Has("edit: refused") || Has("edit: failed")) { Add(Kind::EditFail); return; }
        if (Has("edit: "))               { Add(Kind::EditOk); return; }
        if (Has("combat: boxed up"))     { Add(Kind::BoxUp); return; }
        if (Has("escaping to safe spot") || Has("flee: ") || Has("loot: ran from an opponent")) { Add(Kind::Flee); return; }
        if (Has("combat: walled toward shooter") || Has("combat: ramp rushing the enemy") || Has("combat: pushing")) { Add(Kind::Pressure); return; }
        if (Has("melee: pickaxe hit"))   { Add(Kind::Melee); return; }
        if (Has("elimination: credited=1")) { Add(Kind::Kill); return; }
    }

    // One "bot metrics:" line. Bots = landed bot count the line is normalised against (0 = no rates).
    // Kept short: it is meant to be read next to a match log, not parsed.
    std::string Summary(unsigned Bots) const {
        const double N = Bots ? double(Bots) : 0.0;
        auto Per = [&](Kind K) { return N > 0 ? double(Of(K)) / N : 0.0; };
        auto Pct = [&](Kind Good, Kind Bad) {
            const unsigned A = Of(Good), B = Of(Bad);
            return (A + B) ? 100.0 * double(A) / double(A + B) : 0.0;
        };
        char L[700];
        std::snprintf(L, sizeof(L),
            "bot metrics: bots=%u | landed=%u armed=%u firstGun=%.1fs landMiss=%.0fu | chests=%.2f/bot gunPickups=%.2f/bot stalls=%u gaveUp=%u"
            " | farmSwings=%.1f/bot farmDone=%u | wallTake=%u/%u (%.0f%%) denied=%u edits=%u/%u (%.0f%%)"
            " | boxUp=%u flee=%u pressure=%u melee=%u kills=%u\n",
            Bots, Of(Kind::Landed), Of(Kind::Armed), Mean(Kind::Armed), Mean(Kind::Landed),
            Per(Kind::Chest), Per(Kind::GunPickup), Of(Kind::LootStall), Of(Kind::LootGiveUp),
            Per(Kind::FarmSwing), Of(Kind::FarmDone),
            Of(Kind::WallTakeOk), Of(Kind::WallTakeTry), Pct(Kind::WallTakeOk, Kind::WallTakeDenied), Of(Kind::WallTakeDenied),
            Of(Kind::EditOk), Of(Kind::EditOk) + Of(Kind::EditFail), Pct(Kind::EditOk, Kind::EditFail),
            Of(Kind::BoxUp), Of(Kind::Flee), Of(Kind::Pressure), Of(Kind::Melee), Of(Kind::Kill));
        return std::string(L);
    }
};

} // namespace SyndicateMetrics

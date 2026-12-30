#pragma once
#include <cstdint>
#include <map>

// Loot rules that need no engine types, so Validation/loot-pool-2430-test.cpp can check them.
namespace SyndicateLootRoll
{
    // Category for a roll in [0, sum of weights), each picked in proportion to its weight. -1 if out of range.
    inline int PickCategory(const std::map<int, int>& Weights, int Roll)
    {
        if (Roll < 0)
            return -1;

        for (auto& [Category, Weight] : Weights)
        {
            if (Weight <= 0)
                continue;
            if (Roll < Weight)
                return Category;
            Roll -= Weight;
        }

        return -1;
    }

    // An empty roll is replaced with chest loot only for containers that should never be empty. Floor loot
    // tables have rows that spawn nothing on purpose, so a floor spot falls back only when it has no rows at all.
    inline bool ShouldFallBack(bool bChestOrAmmo, bool bFloor, bool bHasRows)
    {
        return bChestOrAmmo || (bFloor && !bHasRows);
    }
}

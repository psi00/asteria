// Unit tests for the Chapter 4 Season 2 (24.30) loot pool allowlist
// (Erbium/FortniteGame/Public/Syndicate2430LootPool.h) and LootRoll helpers.
// Build and run from an x64 MSVC prompt:
//   cl /EHsc /std:c++17 loot-pool-2430-test.cpp /Fe:loot-pool-2430-test.exe && loot-pool-2430-test.exe
#include "../Erbium/FortniteGame/Public/Syndicate2430LootPool.h"
#include "../Erbium/FortniteGame/Public/LootRoll.h"
#include <cstdio>
#include <map>
#include <set>

static int Failures = 0;
#define CHECK(c, msg) do { if (!(c)) { std::printf("FAIL %s:%d %s\n", __FILE__, __LINE__, msg); ++Failures; } } while (0)

int main() {
    // Patch guard: 24.30 only, not the surrounding seasons.
    CHECK(SyndicateIs2430Patch(24.30f), "24.30 is in patch window");
    CHECK(!SyndicateIs2430Patch(24.20f), "24.20 is before the window");
    CHECK(!SyndicateIs2430Patch(24.40f), "24.40 is after the window");

    // Every curated standard item passes standard and special row filters and is allowed for bots only if it is a gun.
    for (auto Name : Syndicate2430LootPoolItems) {
        CHECK(Syndicate2430LootPoolItem(Name), Name.data());
        CHECK(Syndicate2430LootAllowed(Name, "Loot_AthenaTreasure"), Name.data());
        CHECK(Syndicate2430LootAllowed(Name, "Loot_DisplayCase_Exotics"), Name.data());
        if (Name.rfind("WID_", 0) == 0)
            CHECK(Syndicate2430BotLootItem(Name) == (Name.find("Melee") == std::string_view::npos && Name.find("Launcher") == std::string_view::npos), Name.data());
    }

    // Current 24.30 chest/floor weapons and rarities.
    CHECK(Syndicate2430LootPoolItem("WID_Assault_MusterScoped_Athena_SR"), "Red-Eye legendary allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Assault_Radical_CoreAR_Athena_C"), "Havoc common allowed");
    CHECK(Syndicate2430LootPoolItem("WID_DMR22_Athena_VR"), "DMR epic allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Shotgun_RadicalPump_Athena_C"), "Havoc Pump common allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Shotgun_MusterDPS_Athena_SR"), "Maven Auto legendary allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Shotgun_Combat_Athena_R_Ore_T03"), "Combat rare allowed");
    CHECK(Syndicate2430LootPoolItem("WID_SMG_MusterQuick_Athena_VR"), "Twin Mag epic allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Pistol_AutoHeavyPDW_Athena_SR_Ore_T03"), "Tactical SMG legendary allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Pistol_Muster_Athena_UC"), "Tactical Pistol uncommon allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Pistol_AutoAim"), "Auto-Aim Pistol allowed");
    CHECK(Syndicate2430LootPoolItem("WID_Sniper_Heavy_Athena_SR_Ore_T03"), "Heavy Sniper legendary allowed");
    CHECK(Syndicate2430BotLootItem("WID_Shotgun_RadicalPump_Athena_UC"), "standard gun usable by bots");

    // Exotic/boss/event items stay out of standard chest/floor rolls and are only allowed
    // in the exact 24.30 special tables that own them.
    struct SpecialCase { const char* Name; const char* Group; };
    const SpecialCase Special[] = {
        { "WID_Assault_MusterScoped_Athena_EX", "Loot_DisplayCase_Exotics" },
        { "WID_Assault_Radical_CoreAR_Athena_UR_CloneBoss", "Loot_Boss_CloneBunker" },
        { "WID_Assault_PastaRipper_Athena_MMObj", "Loot_MMO_ClaimPOI_Solo" },
        { "WID_Shotgun_Breach_Athena_X", "Loot_DisplayCase_Exotics" },
        { "WID_Shotgun_RadicalPump_Athena_UR", "Loot_MMO_Bunker_FloorLoot_MythicWep" },
        { "WID_WaffleTruck_Sniper_DragonBreath", "LTG_NPC_Item_S24_DragonBreathSniper" },
        { "WID_Athena_Galileo_Lobster_Realm", "Loot_Boss_Realm" },
        { "Athena_PurpleStuff", "Loot_MMO_ChestCache_Epic_Solo" },
        { "AGID_MMObj_BunkerKeycard", "Loot_Boss_CloneBunker" },
        { "WID_Athena_SMG_Slap_X", "Loot_DisplayCase_Exotics" },
        { "WID_SMG_MusterQuick_Athena_ZeroX", "LTG_NPC_Item_S24_HeistedBlinkMagSMG" },
        { "WID_Shotgun_Stack_Athena_X", "Loot_DisplayCase_Exotics" },
        { "AGID_WaffleTruck_Rocket_Slurp", "Loot_DisplayCase_Exotics" },
    };
    for (const auto& Case : Special) {
        const char* Name = Case.Name;
        CHECK(!Syndicate2430LootPoolItem(Name), Name);
        CHECK(!Syndicate2430LootAllowed(Name, "Loot_AthenaTreasure"), Name);
        CHECK(Syndicate2430SpecialItem(Name), Name);
        CHECK(Syndicate2430SpecialAllowed(Case.Group, Name), Name);
        CHECK(Syndicate2430LootAllowed(Name, Case.Group), Name);
        CHECK(!Syndicate2430LootAllowed(Name, "Loot_SidewaysTreasure_Normal_Unlocked"), Name);
        CHECK(!Syndicate2430LootAllowed(Name, "Loot_AthenaMeteorDrop"), Name);
        CHECK(!Syndicate2430BotLootItem(Name), Name);
    }
    CHECK(!Syndicate2430LootAllowed("WID_Assault_MusterScoped_Athena_EX", "Loot_Boss_Realm"), "special item rejected in another special table");
    CHECK(!Syndicate2430LootAllowed("Athena_PurpleStuff", "Loot_RepublicChest"), "stale event table cannot drop 24.30 special");

    // Old/vaulted and uncurated rarity variants must fail closed in every group.
    const char* Rejected[] = {
        "WID_Assault_Auto_Athena_C_Ore_T03", "WID_Assault_SemiAuto_Athena_R_Ore_T03",
        "WID_Assault_Suppressed_Athena_VR_Ore_T03", "WID_Assault_Heavy_Athena_R_Ore_T03",
        "WID_Assault_RedDotAR_Athena_VR", "WID_Shotgun_Standard_Athena_SR_Ore_T03",
        "WID_Shotgun_SemiAuto_Athena_R_Ore_T03", "WID_Shotgun_Charge_Athena_SR_Ore_T03",
        "WID_Shotgun_MusterPump_Athena_SR", "WID_Shotgun_AutoDrum_Athena_SR_Ore_T03",
        "WID_Pistol_AutoHeavySuppressed_Athena_SR_Ore_T03", "WID_Pistol_Machine_Athena_SR",
        "WID_Pistol_Scavenger_Athena_SR_Ore_T03", "WID_Pistol_RapidFireSMG_Athena_SR_Ore_T03",
        "WID_SMG_Scrap_Athena_SR", "WID_SMG_CoreSMG_Athena_SR", "WID_ChargeSMG_Athena_SR",
        "WID_DMR_Athena_SR", "WID_Sniper_BoltAction_Scope_Athena_SR_Ore_T03",
        "WID_Sniper_NoScope_Athena_SR_Ore_T03", "WID_Sniper_ReactorGrade_Athena_SR_Ore_T03",
        "WID_Launcher_Rocket_Athena_SR_Ore_T03",
        "AGID_Athena_Keycard_Tomato",
        "TID_Floor_Player_Launch_Pad_Athena", "TID_Floor_Spikes_Athena_R_T03",
        "TID_Floor_Player_Jump_Pad_Athena", "TID_Context_BouncePad_Athena",
        "Athena_Rift_Item", "Athena_ShockGrenade", "Athena_KnockGrenade",
        "BID_TestItem", "SID_TestItem",
        // Uncurated rarity variants of allowed families must also fail closed.
        "WID_Shotgun_Combat_Athena_VR", "WID_Pistol_SemiAuto_Athena_SR_Ore_T03",
        "WID_Assault_MusterScoped_Athena_UR",
    };
    for (const char* Name : Rejected) {
        CHECK(!Syndicate2430LootPoolItem(Name), Name);
        CHECK(!Syndicate2430LootAllowed(Name, "Loot_AthenaTreasure"), Name);
        CHECK(!Syndicate2430LootAllowed(Name, "Loot_DisplayCase_Exotics"), Name);
        CHECK(!Syndicate2430LootAllowed(Name, "Loot_Boss_CloneBunker"), Name);
        CHECK(!Syndicate2430BotLootItem(Name), Name);
    }

    // Non-item rows (ammo, resources) are untouched.
    for (const char* Name : { "AthenaAmmoDataBulletsLight", "AthenaAmmoDataBulletsMedium",
                               "AthenaAmmoDataBulletsHeavy", "AthenaAmmoDataShells",
                               "AmmoDataRockets", "WoodItemData", "StoneItemData", "MetalItemData",
                               "Athena_WadsItemData" }) {
        CHECK(Syndicate2430LootType(Name) == (std::string_view(Name) == "Athena_WadsItemData" ? true : false), Name);
        CHECK(Syndicate2430LootAllowed(Name, "Loot_AthenaTreasure"), Name);
        CHECK(Syndicate2430LootAllowed(Name, "Loot_DisplayCase_Exotics"), Name);
    }

    // Standard vs special tier groups.
    for (const char* Group : { "Loot_ApolloTreasure_Rare", "Loot_AthenaTreasure", "Loot_AthenaFloorLoot",
                               "Loot_AthenaFloorLoot_Warmup", "Loot_ApolloAmmoBox_Rare",
                               "Loot_ApolloRodBox", "Loot_AthenaIceBox", "Loot_FoodBox_Produce",
                               "Loot_AthenaWadSafe", "Loot_AthenaFlopper_Default", "Loot_AthenaLlama",
                               "Loot_ClaimPOI_Reward_Solo", "Loot_HighQuality_Animal_HighThreat",
                               "Loot_Animal_Boar", "Loot_ForagedItem_Forest", "Loot_GatheredItem_Apple",
                               "LTG_Vend_Item_Shotgun_Blue", "Loot_AI_Llama_Flee" })
        CHECK(Syndicate2430StandardLootGroup(Group), Group);
    for (const char* Group : { "Loot_DisplayCase_Exotics", "Loot_DisplayCase_Healing", "Loot_DisplayCase_HT_Weps",
                               "Loot_Boss_CloneBunker", "Loot_RepublicChest", "Loot_AoT_Chest",
                               "Loot_Clonetrooper", "Loot_Specialist_Heavy", "Loot_MMO_ChestCache_Epic_Solo",
                               "Loot_MMO_ClaimPOI_Solo", "Loot_MMO_Bunker_FloorLoot_MythicWep",
                               "LTG_Vend_Malfunction", "Loot_AI_Llama_Eliminated",
                               "Loot_ApolloBoss_Fake" })
        CHECK(!Syndicate2430StandardLootGroup(Group), Group);

    CHECK(Syndicate2430LootRowAllowed("WID_Shotgun_RadicalPump_Athena_VR", "Loot_AthenaTreasure"), "standard chest keeps 24.30 gun");
    CHECK(!Syndicate2430LootRowAllowed("WID_Shotgun_Standard_Athena_SR_Ore_T03", "Loot_AthenaTreasure"), "standard chest drops old gun");
    CHECK(!Syndicate2430LootRowAllowed("WID_Shotgun_Breach_Athena_X", "Loot_AthenaTreasure"), "standard chest drops exotic");
    CHECK(Syndicate2430LootRowAllowed("WID_Shotgun_Breach_Athena_X", "Loot_DisplayCase_Exotics"), "special display case keeps 24.30 exotic");
    CHECK(!Syndicate2430LootRowAllowed("WID_Shotgun_Breach_Athena_X", "Loot_RepublicChest"), "stale event table drops no 24.30 exotic");
    CHECK(!Syndicate2430LootRowAllowed("WID_Shotgun_SemiAuto_Athena_VR_Ore_T03", "Loot_DisplayCase_Exotics"), "special group drops old gun");
    CHECK(Syndicate2430LootRowAllowed("Athena_WadsItemData", "Loot_AthenaTreasure"), "standard chest keeps gold bars");
    CHECK(Syndicate2430LootRowAllowed("WID_Athena_HealSpray", "Loot_AthenaTreasure"), "standard chest keeps Med Mist");
    CHECK(!Syndicate2430LootRowAllowed("WID_Athena_SMG_Slap_X", "Loot_AthenaTreasure"), "standard chest drops Heisted SMG");

    // Roll helpers: category weights and empty-roll fallback.
    const std::map<int, int> Weights{ { 0, 0 }, { 1, 70 }, { 2, 25 }, { 3, 5 } };
    std::map<int, int> Hits;
    for (int Roll = 0; Roll < 100; ++Roll) ++Hits[SyndicateLootRoll::PickCategory(Weights, Roll)];
    CHECK(Hits[1] == 70 && Hits[2] == 25 && Hits[3] == 5, "categories follow their weights exactly");
    CHECK(!Hits.count(0) && !Hits.count(-1), "zero weight is never picked and every roll in range picks");
    CHECK(SyndicateLootRoll::PickCategory(Weights, 100) == -1 && SyndicateLootRoll::PickCategory(Weights, -1) == -1, "rolls out of range pick nothing");
    CHECK(!SyndicateLootRoll::ShouldFallBack(false, true, true), "an empty floor roll stays empty");
    CHECK(SyndicateLootRoll::ShouldFallBack(false, true, false), "a build without floor rows still gets floor loot");
    CHECK(SyndicateLootRoll::ShouldFallBack(true, false, true) && SyndicateLootRoll::ShouldFallBack(true, false, false), "chests and ammo boxes never open empty");

    if (Failures == 0)
        std::printf("loot-pool-2430-test: PASS\n");
    else
        std::printf("loot-pool-2430-test: %d failure(s)\n", Failures);
    return Failures ? 1 : 0;
}

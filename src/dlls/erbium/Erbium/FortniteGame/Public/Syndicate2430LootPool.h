#pragma once
#include <initializer_list>
#include <string_view>

// Chapter 4: Season 2 (24.30, MEGA) Battle Royale loot pool.
// Source: the 24.30 build's own positive-weight loot tables (AthenaCompositeLTD/LP and the loaded
// FortGameFeatureData tables). The tables are a composite over many seasons: current rows have a
// positive weight, vaulted/old rows are usually weight 0, but some special tables still carry stale
// positive entries (for example old trap/llama/event rows). This allowlist is the exact 24.30 pool
// used by both the player loot path (row filtering) and the bot pool/loadout code.
inline bool SyndicateIs2430Patch(float Version)
{
    return Version >= 24.30f && Version < 24.40f;
}

// Exact item IDs (including rarity), not prefixes: unlisted rarity variants and old-season items
// fail closed even if a stale row has weight left over.
inline constexpr std::string_view Syndicate2430LootPoolItems[] = {
        // Assault rifles: Red-Eye (MusterScoped) and Havoc Suppressed (Radical CoreAR).
        "WID_Assault_MusterScoped_Athena_C", "WID_Assault_MusterScoped_Athena_UC",
        "WID_Assault_MusterScoped_Athena_R", "WID_Assault_MusterScoped_Athena_VR",
        "WID_Assault_MusterScoped_Athena_SR",
        "WID_Assault_Radical_CoreAR_Athena_C", "WID_Assault_Radical_CoreAR_Athena_UC",
        "WID_Assault_Radical_CoreAR_Athena_R", "WID_Assault_Radical_CoreAR_Athena_VR",
        "WID_Assault_Radical_CoreAR_Athena_SR",
        // DMR.
        "WID_DMR22_Athena_UC", "WID_DMR22_Athena_R", "WID_DMR22_Athena_VR", "WID_DMR22_Athena_SR",
        // Shotguns: Havoc Pump (RadicalPump), Maven Auto (MusterDPS), Combat.
        "WID_Shotgun_RadicalPump_Athena_C", "WID_Shotgun_RadicalPump_Athena_UC",
        "WID_Shotgun_RadicalPump_Athena_R", "WID_Shotgun_RadicalPump_Athena_VR",
        "WID_Shotgun_RadicalPump_Athena_SR",
        "WID_Shotgun_MusterDPS_Athena_C", "WID_Shotgun_MusterDPS_Athena_UC",
        "WID_Shotgun_MusterDPS_Athena_R", "WID_Shotgun_MusterDPS_Athena_VR",
        "WID_Shotgun_MusterDPS_Athena_SR",
        "WID_Shotgun_Combat_Athena_C_Ore_T03", "WID_Shotgun_Combat_Athena_UC_Ore_T03",
        "WID_Shotgun_Combat_Athena_R_Ore_T03", "WID_Shotgun_Combat_Athena_VR_Ore_T03",
        "WID_Shotgun_Combat_Athena_SR_Ore_T03",
        // SMGs: Twin Mag (MusterQuick) and Tactical SMG (AutoHeavyPDW).
        "WID_SMG_MusterQuick_Athena_C", "WID_SMG_MusterQuick_Athena_UC",
        "WID_SMG_MusterQuick_Athena_R", "WID_SMG_MusterQuick_Athena_VR",
        "WID_SMG_MusterQuick_Athena_SR",
        "WID_Pistol_AutoHeavyPDW_Athena_C_Ore_T03", "WID_Pistol_AutoHeavyPDW_Athena_UC_Ore_T03",
        "WID_Pistol_AutoHeavyPDW_Athena_R_Ore_T03", "WID_Pistol_AutoHeavyPDW_Athena_VR_Ore_T03",
        "WID_Pistol_AutoHeavyPDW_Athena_SR_Ore_T03",
        // Pistols: Tactical Pistol (Muster) and Auto-Aim Pistol.
        "WID_Pistol_Muster_Athena_C", "WID_Pistol_Muster_Athena_UC",
        "WID_Pistol_Muster_Athena_R", "WID_Pistol_Muster_Athena_VR",
        "WID_Pistol_Muster_Athena_SR", "WID_Pistol_AutoAim",
        // Sniper: Heavy Sniper Rifle.
        "WID_Sniper_Heavy_Athena_R_Ore_T03", "WID_Sniper_Heavy_Athena_VR_Ore_T03",
        "WID_Sniper_Heavy_Athena_SR_Ore_T03",
        // Season/event gear that is part of the 24.30 standard floor/chest consumable pool.
        "WID_Melee_Katana", "WID_Melee_Katana_R", "WID_Launcher_FeyCrab",
        "WID_PlotTwistRifle", "AGID_NyxGlass",
        // Healing, shields, throwables, gold and keys.
        "Athena_Bandage", "Athena_Medkit", "Athena_ShieldSmall", "Athena_Shields",
        "Athena_ChillBronco", "Athena_SilverBlazer_V2", "WID_Athena_HealSpray",
        "WID_Athena_EnergyDrink", "WID_Athena_ShieldGenerator",
        "Athena_Grenade", "WID_Athena_Grenade_Molotov",
        "Athena_WadsItemData", "AGID_KeysAndLocks_Key",
        // Fish, produce, foraged items and animal drops from the 24.30 world containers.
        "WID_Athena_Flopper", "WID_Athena_FlopperSmall", "WID_Athena_Flopper_Shield",
        "WID_Athena_FloppingRabbit",
        "WID_Athena_Apple", "WID_Athena_Banana", "WID_Athena_Cabbage", "WID_Athena_Coconut",
        "WID_Athena_Corn", "WID_Athena_ShieldMushroom", "WID_Athena_SlurpMushroom",
        "WID_Athena_Meat",
        "Athena_Foraged_HealthSmall", "Athena_Foraged_HealthSmall_V2",
        "Athena_Foraged_MolotovFireflies", "Athena_Foraged_ShieldsSmall",
        "Athena_Foraged_SilkyMoose", "Athena_Foraged_SpookyMist",
};

// 24.30-only boss, vault/display-case and event items. These never come from the standard
// chest/floor allowlist; only their own special groups can roll them.
inline constexpr std::string_view Syndicate2430SpecialItems[] = {
        "AGID_MMObj_BunkerKeycard", "Athena_PurpleStuff", "AGID_WaffleTruck_Rocket_Slurp",
        "WID_Assault_MusterScoped_Athena_EX", "WID_Assault_PastaRipper_Athena_MMObj",
        "WID_Assault_Radical_CoreAR_Athena_UR_CloneBoss",
        "WID_Athena_SMG_Slap_X", "WID_SMG_MusterQuick_Athena_ZeroX",
        "WID_Shotgun_Breach_Athena_X", "WID_Shotgun_RadicalPump_Athena_UR",
        "WID_Shotgun_Stack_Athena_X", "WID_WaffleTruck_Sniper_DragonBreath",
        "WID_Athena_Galileo_Lobster_Realm",
};

inline bool Syndicate2430LootPoolItem(std::string_view Name)
{
    for (auto Exact : Syndicate2430LootPoolItems)
        if (Name == Exact)
            return true;
    return false;
}

inline bool Syndicate2430SpecialItem(std::string_view Name)
{
    for (auto Exact : Syndicate2430SpecialItems)
        if (Name == Exact)
            return true;
    return false;
}

// Loot tables also hold ammo, resources and other non-item entries. Only item families are
// restricted; world entries such as AthenaAmmoData*, WoodItemData, etc. pass through untouched.
inline bool Syndicate2430LootType(std::string_view Name)
{
    return Name.rfind("WID_", 0) == 0 || Name.rfind("WMID_", 0) == 0
        || Name.rfind("TID_", 0) == 0 || Name.rfind("AGID_", 0) == 0
        || Name.rfind("Athena_", 0) == 0 || Name.rfind("BID_", 0) == 0
        || Name.rfind("SID_", 0) == 0 || Name.rfind("GID_", 0) == 0
        || Name.rfind("RID_", 0) == 0 || Name.rfind("NID_", 0) == 0
        || Name.rfind("CID_", 0) == 0 || Name.rfind("EID_", 0) == 0;
}

// Standard groups (chests, floor loot, ammo boxes, vending, llamas, fishing/food/forage containers,
// POI rewards and animal drops) use only the standard pool. Special 24.30 items are allowed only
// in the specific boss/vault/event tables that own them. Everything else is rejected.
inline bool Syndicate2430StandardLootGroup(std::string_view Group)
{
    static constexpr std::string_view Prefixes[] = {
        "Loot_ApolloAmmoBox_Rare", "Loot_ApolloRodBox", "Loot_ApolloTreasure_Rare",
        "Loot_AthenaTreasure", "Loot_AthenaFloorLoot", "Loot_AthenaAmmo",
        "Loot_AthenaLlama", "Loot_AthenaIceBox", "Loot_CoolerBox", "Loot_FoodBox_",
        "Loot_AthenaWad", "Loot_AthenaFlopper", "Loot_AthenaVending",
        "Loot_AthenaSupplyDrop", "Loot_AthenaSCM", "Loot_AthenaTest",
        "Loot_ClaimPOI_Reward_", "Loot_HighQuality_Animal_", "Loot_Animal_",
        "Loot_ForagedItem_", "Loot_GatheredItem_", "LTG_Vend_Item_",
    };
    for (auto Prefix : Prefixes)
        if (Group.rfind(Prefix, 0) == 0)
            return true;
    return Group == "Loot_AI_Llama_Flee";
}

inline bool Syndicate2430GroupIn(std::string_view Group, std::initializer_list<std::string_view> Groups)
{
    for (auto Candidate : Groups)
        if (Group == Candidate)
            return true;
    return false;
}

// 24.30 special items are valid only in the exact tables that roll them; stale/old event,
// vault or boss tables carrying a leftover positive row must not drop them.
inline bool Syndicate2430SpecialAllowed(std::string_view Group, std::string_view Name)
{
    if (Syndicate2430StandardLootGroup(Group))
        return false;
    if (Name == "AGID_MMObj_BunkerKeycard" || Name == "WID_Assault_Radical_CoreAR_Athena_UR_CloneBoss")
        return Group == "Loot_Boss_CloneBunker";
    if (Name == "WID_Athena_Galileo_Lobster_Realm")
        return Group == "Loot_Boss_Realm";
    if (Name == "WID_Assault_PastaRipper_Athena_MMObj")
        return Group.rfind("Loot_MMO_ClaimPOI_", 0) == 0;
    if (Name == "Athena_PurpleStuff")
        return Group == "Loot_MMO_Bunker_FloorLoot_SlurpJuice"
            || Group.rfind("Loot_MMO_ChestCache_", 0) == 0
            || Group.rfind("Loot_MMO_ClaimPOI_", 0) == 0;
    if (Name == "WID_Shotgun_RadicalPump_Athena_UR")
        return Group == "Loot_MMO_Bunker_FloorLoot_MythicWep";
    if (Name == "AGID_WaffleTruck_Rocket_Slurp")
        return Syndicate2430GroupIn(Group, {"LTG_Vend_Malfunction", "Loot_AI_Llama_Eliminated", "Loot_DisplayCase_Exotics"});
    if (Name == "WID_Assault_MusterScoped_Athena_EX")
        return Syndicate2430GroupIn(Group, {"LTG_NPC_Item_S24_HeistedExplosiveRedEye", "LTG_Vend_Malfunction", "Loot_DisplayCase_Exotics"});
    if (Name == "WID_Athena_SMG_Slap_X" || Name == "WID_Shotgun_Stack_Athena_X")
        return Syndicate2430GroupIn(Group, {"LTG_Vend_Malfunction", "Loot_DisplayCase_Exotics"});
    if (Name == "WID_SMG_MusterQuick_Athena_ZeroX")
        return Syndicate2430GroupIn(Group, {"LTG_NPC_Item_S24_HeistedBlinkMagSMG", "LTG_Vend_Malfunction", "Loot_DisplayCase_Exotics"});
    if (Name == "WID_Shotgun_Breach_Athena_X")
        return Syndicate2430GroupIn(Group, {"LTG_NPC_Item_S24_HeistedBreacherShotgun", "LTG_Vend_Malfunction", "Loot_DisplayCase_Exotics"});
    if (Name == "WID_WaffleTruck_Sniper_DragonBreath")
        return Syndicate2430GroupIn(Group, {"LTG_NPC_Item_S24_DragonBreathSniper", "LTG_Vend_Malfunction", "Loot_DisplayCase_Exotics"});
    return false;
}

inline bool Syndicate2430LootAllowed(std::string_view Name, std::string_view Group)
{
    if (!Syndicate2430LootType(Name))
        return true; // ammo, resources, other non-item table rows
    if (Syndicate2430LootPoolItem(Name))
        return true;
    return Syndicate2430SpecialItem(Name) && Syndicate2430SpecialAllowed(Group, Name);
}

// Bots use only ordinary guns from the standard 24.30 pool, never boss/exotic/event loot.
inline bool Syndicate2430BotLootItem(std::string_view Name)
{
    return Syndicate2430LootPoolItem(Name) && Name.rfind("WID_", 0) == 0
        && Name.find("Melee") == std::string_view::npos
        && Name.find("Launcher") == std::string_view::npos;
}

// Single row-filter decision shared by the live loot path and the unit tests.
inline bool Syndicate2430LootRowAllowed(std::string_view Name, std::string_view Group)
{
    return Syndicate2430LootAllowed(Name, Group);
}

using BepInEx;
using HarmonyLib;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;

namespace Sona.Valheim;

/// <summary>Where BepInEx starts Sona, and what it has to know about the game's screen.</summary>
[BepInPlugin("dev.sona.valheim", "Sona", "0.1.0")]
public sealed class Mod : GameMod
{
    /// <summary>A layer without a name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.1f, 0.08f, 0.06f);
    static bool held;

    protected override string Game => "valheim";

    protected override void UpdatePeople(float seconds) => People.Update(seconds);

    protected override MenuWindow? MakeMenu()
    {
        if (Menu.instance == null) return null;
        var look = new GameLook(Menu.instance.GetComponentsInChildren<Button>(true), Background);
        // Players see themselves here, so there is no doll at first. The other corners have the game's own displays.
        return new MenuWindow(look, People.Paint, StageLayer, "bottomRight", dollOn: false);
    }

    protected override Moment Look()
    {
        Player me = Player.m_localPlayer;
        bool inMenu = Menu.IsVisible(), busy = InventoryGui.IsVisible() || StoreGui.IsVisible() || Minimap.IsOpen() || Hud.IsPieceSelectionVisible();
        return new Moment
        {
            Playing = me != null && !me.IsDead() && !inMenu && !busy,
            InMenu = inMenu,
            Typing = Console.IsVisible() || TextInput.IsVisible() || (Chat.instance != null && Chat.instance.HasFocus()),
            Player = me != null && Hud.instance != null && !Hud.instance.m_userHidden ? People.Me : null,
        };
    }

    protected override void Hold(bool held) => Mod.held = held;

    protected override void HoldMouse(bool held) => Mod.held = held;

    /// <summary>The game asks here whether the player may walk, look and hit.</summary>
    [HarmonyPatch(typeof(PlayerController), nameof(PlayerController.TakeInput))]
    static class Listening
    {
        static void Postfix(ref bool __result) => __result &= !held;
    }

    /// <summary>And here whether they may build and use things.</summary>
    [HarmonyPatch(typeof(Player), nameof(Player.TakeInput))]
    static class Building
    {
        static void Postfix(ref bool __result) => __result &= !held;
    }

    /// <summary>The distance of the camera.</summary>
    [HarmonyPatch(typeof(ZInput), nameof(ZInput.GetMouseScrollWheel))]
    static class Zooming
    {
        static void Postfix(ref float __result) => __result = held ? 0 : __result;
    }

    /// <summary>Escape closes what is open of ours.</summary>
    [HarmonyPatch(typeof(Menu), nameof(Menu.Show))]
    static class Pausing
    {
        static bool Prefix() => !held;
    }
}

using System.Linq;
using BepInEx;
using HarmonyLib;
using RoR2;
using RoR2.CameraModes;
using RoR2.UI;
using Sona.Unity;
using TMPro;
using UnityEngine;

namespace Sona.RiskOfRain2;

/// <summary>Where BepInEx starts Sona, and what it has to know about the game's screen.</summary>
[BepInPlugin("dev.sona.riskofrain2", "Sona", "0.1.0")]
public sealed class Mod : GameMod
{
    /// <summary>A layer without a name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.08f, 0.09f, 0.12f);
    static bool held, spinning;
    /// <summary>The frame in which the menu or the wheel closed.</summary>
    static int closed;

    /// <summary>The game shows the mouse for as long as somebody counts this up.</summary>
    static MPEventSystem? pointer;

    static LocalUser? Me => LocalUserManager.GetFirstLocalUser();

    protected override string Game => "risk-of-rain-2";

    protected override bool HasPointer => true;

    protected override float MouseSpeed => 0.25f;

    protected override void UpdatePeople(float seconds) => People.Update(seconds);

    protected override MenuWindow? MakeMenu()
    {
        // The first survivor brings the material, at the latest in the lobby, and there are buttons, too.
        if (People.Paint == null) return null;
        HGButton[] buttons = FindObjectsOfType<HGButton>();
        if (buttons.Length == 0) return null;
        Sona.Unity.Menu.More = () => new[]
        {
            new Sona.Unity.Menu.Row(Texts.Pick("Items on the avatar", "Предметы на аватаре"), People.ShowsItems, on => Sona.Unity.Engine.SetOption("items", on)),
        };
        // Players see themselves here, so there is no doll at first.
        return new MenuWindow(new GameLook(buttons, Background), People.Paint, StageLayer, "topLeft", dollOn: false);
    }

    protected override Moment Look()
    {
        LocalUser? me = Me;
        MPEventSystem? events = me?.eventSystem;
        bool lobby = PreGameController.instance != null, paused = PauseScreenController.instancesList.Count > 0;
        bool playing = me != null && me.cachedBody != null && events != null && !events.isCursorVisible && !lobby && !paused;
        return new Moment
        {
            Playing = playing,
            InMenu = lobby || paused,
            Typing = events != null && events.currentSelectedGameObject != null && events.currentSelectedGameObject.GetComponentInParent<TMP_InputField>() != null,
            Player = playing ? People.Me : null,
        };
    }

    protected override void Hold(bool held)
    {
        if (held == Mod.held) return;
        Mod.held = held;
        if (held)
        {
            pointer = Me?.eventSystem;
            if (pointer != null) pointer.cursorOpenerCount++;
        }
        else if (pointer != null)
        {
            pointer.cursorOpenerCount--;
            pointer = null;
        }
        closed = Time.frameCount;
    }

    protected override void HoldMouse(bool held) => (spinning, closed) = (held, Time.frameCount);

    /// <summary>The game asks here what the player may do. With the wheel they can go on walking.</summary>
    [HarmonyPatch(typeof(PlayerCharacterMasterController), nameof(PlayerCharacterMasterController.CanSendBodyInput))]
    static class Acting
    {
        static void Postfix(ref bool __result, ref bool onlyAllowMovement)
        {
            __result &= !held;
            onlyAllowMovement |= spinning;
        }
    }

    [HarmonyPatch(typeof(CameraModePlayerBasic), nameof(CameraModePlayerBasic.CollectLookInputInternal))]
    static class Looking
    {
        static bool Prefix() => !held && !spinning;
    }

    /// <summary>Escape closes what is open of ours. The game may hear of the key a frame later.</summary>
    [HarmonyPatch(typeof(PauseManager), nameof(PauseManager.CCTogglePause))]
    static class Pausing
    {
        static bool Prefix() => !held && !spinning && Time.frameCount > closed + 1;
    }
}

using BepInEx;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;

namespace Sona.ContentWarning;

/// <summary>Where BepInEx starts Sona, and what it has to know about the game's screen.</summary>
[BepInPlugin("dev.sona.contentwarning", "Sona", "0.1.0")]
public sealed class Mod : GameMod
{
    /// <summary>A layer without a name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.05f, 0.05f, 0.07f);

    protected override string Game => "content-warning";

    protected override void UpdatePeople(float seconds) => People.Update(seconds);

    protected override MenuWindow? MakeMenu()
    {
        if (EscapeMenu.Instance == null) return null;
        (Sona.Unity.Menu.HasVoices, Sona.Unity.Menu.FollowsBodies) = (true, true);
        var look = new GameLook(EscapeMenu.Instance.GetComponentsInChildren<Button>(true), Background);
        // Health, oxygen and items are on the left and at the bottom.
        return new MenuWindow(look, People.Paint, StageLayer, "topRight", dollOn: true);
    }

    protected override Moment Look()
    {
        Player me = Player.localPlayer;
        bool alive = me != null && !me.data.dead, inMenu = EscapeMenu.Instance != null && EscapeMenu.Instance.Open;
        bool busy = alive && (me!.data.hookedIntoTerminal || me.data.isInCostomizeTerminal || me.data.isInTitleCardTerminal);
        return new Moment { Playing = alive && !inMenu && !busy, InMenu = inMenu, Typing = busy, Player = alive && !busy ? People.Me : null };
    }

    /// <summary>The game overrides what the player does in the same way, for example while a monster drags them.</summary>
    protected override void Hold(bool held)
    {
        People.Frozen = held;
        if (held) return;
        Cursor.lockState = CursorLockMode.Locked;
        Cursor.visible = false;
    }

    protected override void HoldMouse(bool held) => People.WheelOpen = held;
}

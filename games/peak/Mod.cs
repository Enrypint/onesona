using System.Linq;
using BepInEx;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;
using Moment = Sona.Unity.Moment;
using Scout = Character;

namespace Sona.Peak;

/// <summary>Where BepInEx starts Sona, and what it has to know about the game's screen.</summary>
[BepInPlugin("dev.sona.peak", "Sona", "0.1.0")]
public sealed class Mod : GameMod
{
    /// <summary>A layer without a name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.12f, 0.1f, 0.09f);

    protected override string Game => "peak";

    protected override void UpdatePeople(float seconds) => People.Update(seconds);

    protected override Sona.Unity.MenuWindow? MakeMenu()
    {
        if (GUIManager.instance == null) return null;
        (Sona.Unity.Menu.HasVoices, Sona.Unity.Menu.FollowsBodies) = (true, true);
        var look = new GameLook(GUIManager.instance.pauseMenu.GetComponentsInChildren<Button>(true), Background);
        // Stamina, items and what hurts take the lower edge.
        return new Sona.Unity.MenuWindow(look, People.Paint, StageLayer, "topRight", dollOn: true);
    }

    protected override Moment Look()
    {
        Scout me = Scout.localCharacter;
        GUIManager screen = GUIManager.instance;
        bool alive = me != null && !me.data.dead && !me.data.fullyPassedOut, free = screen != null && !screen.windowShowingCursor && !screen.windowBlockingInput;
        return new Moment
        {
            Playing = alive && free,
            InMenu = GUIManager.InPauseMenu,
            Player = alive && free && screen!.hudCanvas.enabled && People.InFirstPerson(me!) ? People.Me : null,
        };
    }

    /// <summary>The game stops the player for as long as one of its windows is open. Ours counts as one.</summary>
    protected override void Hold(bool held)
    {
        if (held) GUIManager.instance.windowBlockingInput = GUIManager.instance.windowShowingCursor = true;
        else GUIManager.instance.UpdateWindowStatus();
    }
}

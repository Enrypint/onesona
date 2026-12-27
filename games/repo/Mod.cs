using System.Linq;
using BepInEx;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;

namespace Sona.Repo;

/// <summary>Where BepInEx starts Sona, and what it has to know about the game's screen.</summary>
[BepInPlugin("dev.sona.repo", "Sona", "0.1.0")]
public sealed class Mod : GameMod
{
    /// <summary>A layer without a name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.05f, 0.05f, 0.06f);
    /// <summary>The game frees the mouse and stops the player for a moment only, so it is told again every frame.</summary>
    const float Moment = 0.1f;

    protected override string Game => "repo";

    protected override void UpdatePeople(float seconds) => People.Update(seconds);

    /// <summary>The game's menus are made of letters without buttons under them, so ours has plain ones.</summary>
    protected override MenuWindow? MakeMenu()
    {
        if (MenuManager.instance == null) return null;
        Sona.Unity.Menu.HasVoices = true;
        return new MenuWindow(new GameLook(Enumerable.Empty<Button>(), Background), People.Paint, StageLayer, "bottomLeft", dollOn: true);
    }

    protected override Moment Look()
    {
        PlayerAvatar me = PlayerAvatar.instance;
        bool inMenu = MenuManager.instance.currentMenuPage != null, inGame = me != null && !SemiFunc.MenuLevel();
        return new Moment
        {
            Playing = inGame && !me!.deadSet && !inMenu,
            InMenu = inMenu,
            Typing = !SemiFunc.NoTextInputsActive(),
            Player = inGame && !me!.deadSet ? People.Me : null,
        };
    }

    protected override void Hold(bool held)
    {
        if (!held) return;
        CursorManager.instance.Unlock(Moment);
        SemiFunc.InputDisableMovement();
        SemiFunc.InputDisableAiming();
    }
}

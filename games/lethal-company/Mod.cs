using System.Linq;
using BepInEx;
using GameNetcodeStuff;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;

namespace Sona.LethalCompany;

/// <summary>Where BepInEx starts Sona, and what it has to know about the game's screen.</summary>
[BepInPlugin("dev.sona.lethalcompany", "Sona", "0.1.0")]
public sealed class Mod : GameMod
{
    /// <summary>A layer without a name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.06f, 0.05f, 0.05f);

    static PlayerControllerB? Me => GameNetworkManager.Instance == null ? null : GameNetworkManager.Instance.localPlayerController;

    protected override string Game => "lethal-company";

    protected override void UpdatePeople(float seconds) => People.Update(Me, seconds);

    protected override MenuWindow? MakeMenu()
    {
        // The first player brings the material, and by then the pause menu is there, too.
        if (People.Paint == null || Me == null) return null;
        Sona.Unity.Menu.HasVoices = true;
        var look = new GameLook(Me.quickMenuManager.menuContainer.GetComponentsInChildren<Button>(true), Background);
        // The clock, the items and the chat leave this corner free.
        return new MenuWindow(look, People.Paint, StageLayer, "topRight", dollOn: true);
    }

    protected override Moment Look() => new()
    {
        Playing = Me != null && !Me.isPlayerDead && !Me.quickMenuManager.isMenuOpen && !Me.inTerminalMenu,
        InMenu = Me != null && Me.quickMenuManager.isMenuOpen,
        Typing = Me == null || Me.isTypingChat || Me.inTerminalMenu,
        // In third person, which other mods add, the body is more than a shadow.
        Player = Me != null && !HUDManager.Instance.hudHidden && Me.thisPlayerModelArms.enabled ? People.Me : null,
    };

    protected override void Hold(bool held)
    {
        if (Me == null || Me.quickMenuManager.isMenuOpen) return;
        (Me.disableLookInput, Me.disableMoveInput) = (held, held);
        if (held) return;
        Cursor.lockState = CursorLockMode.Locked;
        Cursor.visible = false;
    }
}

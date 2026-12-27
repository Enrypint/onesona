using HarmonyLib;
using Il2CppScheduleOne;
using Il2CppScheduleOne.DevUtilities;
using Il2CppScheduleOne.PlayerScripts;
using Il2CppScheduleOne.UI;
using Il2CppScheduleOne.UI.MainMenu;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;

namespace Sona.ScheduleOne;

/// <summary>Shows the avatar menu in the main menu, the pause menu and the world, in the style of the game's settings screen.</summary>
static class Picker
{
    /// <summary>A layer that the game uses to photograph items, away from the world.</summary>
    const string StageLayer = "IconGeneration";
    static readonly Color Background = new(0.09f, 0.09f, 0.1f);
    /// <summary>How many pixels the game counts as one, roughly.</summary>
    const float Pixels = 7;

    static MenuWindow? menu;
    static bool wheelOpen;

    static bool InMainMenu => Player.Local == null;
    static bool Paused => !InMainMenu && Singleton<PauseMenu>.Instance.IsPaused;

    public static void Update(KeyCode menuKey, KeyCode wheelKey, float seconds)
    {
        if (menu == null)
        {
            // Both the main menu and the world have a settings screen, but not while the game loads.
            SettingsScreen screen = Object.FindObjectOfType<SettingsScreen>(true);
            if (screen == null) return;
            var look = new GameLook(screen.GetComponentsInChildren<Button>(true), Background);
            // The game's own displays leave this corner free, and the hands in first person are mostly on the right.
            menu = new MenuWindow(look, People.Paint, LayerMask.NameToLayer(StageLayer), "bottomLeft", dollOn: true);
            menu.Shown += HoldPlayer;
            menu.Spun += HoldMouse;
        }

        HUD hud = Singleton<HUD>.Instance;
        menu.Update(new Moment
        {
            Playing = !InMainMenu && Cursor.lockState == CursorLockMode.Locked,
            InMenu = InMainMenu || Paused,
            Typing = GameInput.IsTyping,
            Mouse = GameInput.MouseDelta * Pixels,
            Player = hud != null && hud.canvas.enabled && !Player.Local!.ThirdPersonMeshesVisibleToLocalPlayer ? People.Me : null,
        }, menuKey, wheelKey, seconds);
    }

    static void HoldMouse(bool held)
    {
        wheelOpen = held;
        if (!InMainMenu) PlayerSingleton<PlayerCamera>.Instance.SetCanLook(!held);
    }

    /// <summary>In the world the player must not walk, look or shoot while the menu is open.</summary>
    static void HoldPlayer(bool held)
    {
        if (InMainMenu || Paused) return;
        PlayerCamera camera = PlayerSingleton<PlayerCamera>.Instance;
        if (held) camera.AddActiveUIElement("Sona");
        else camera.RemoveActiveUIElement("Sona");
        camera.SetCanLook(!held);
        PlayerSingleton<PlayerMovement>.Instance.CanMove = !held;
        Cursor.lockState = held ? CursorLockMode.None : CursorLockMode.Locked;
        Cursor.visible = held;
    }

    /// <summary>The first two buttons are those of the mouse.</summary>
    [HarmonyPatch(typeof(GameInput), nameof(GameInput.GetButton))]
    static class Holding
    {
        static void Postfix(GameInput.ButtonCode buttonCode, ref bool __result) => __result &= !wheelOpen || buttonCode > GameInput.ButtonCode.SecondaryClick;
    }

    [HarmonyPatch(typeof(GameInput), nameof(GameInput.GetButtonDown))]
    static class Pressing
    {
        static void Postfix(GameInput.ButtonCode buttonCode, ref bool __result) => __result &= !wheelOpen || buttonCode > GameInput.ButtonCode.SecondaryClick;
    }

    [HarmonyPatch(typeof(GameInput), "get_" + nameof(GameInput.MouseScrollDelta))]
    static class Scrolling
    {
        static void Postfix(ref float __result) => __result = wheelOpen ? 0 : __result;
    }

    /// <summary>Escape and a right click lead back or out of the wheel, not of the game's own screens.</summary>
    [HarmonyPatch(typeof(GameInput), nameof(GameInput.Exit))]
    static class Leaving
    {
        static bool Prefix() => !wheelOpen;
    }
}

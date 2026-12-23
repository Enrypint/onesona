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
    const float MouseSpeed = 0.02f;

    static MenuWindow? menu;
    static Doll? doll;
    static bool turning;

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
            menu = new MenuWindow(look, People.Paint, LayerMask.NameToLayer(StageLayer));
            menu.Shown += HoldPlayer;
            // The game's own displays leave this corner free, and the hands in first person are mostly on the right.
            Doll.AtFirst = (true, "bottomLeft");
            doll = new Doll(LayerMask.NameToLayer(StageLayer));
        }

        bool typing = GameInput.IsTyping;
        if (!typing && Input.GetKeyDown(menuKey)) menu.Show(!menu.IsOpen);
        else if (menu.IsOpen && Input.GetKeyDown(KeyCode.Escape)) menu.Show(false);
        menu.Update(InMainMenu || Paused, menuKey, seconds);

        bool playing = !InMainMenu && !typing && Cursor.lockState == CursorLockMode.Locked;
        bool open = menu.Spin(playing && Input.GetKey(wheelKey), GameInput.MouseDelta * MouseSpeed, seconds);
        if (open != turning && !InMainMenu) PlayerSingleton<PlayerCamera>.Instance.SetCanLook(!open);
        turning = open;
        HUD hud = Singleton<HUD>.Instance;
        doll!.Update(People.Me, playing && !Player.Local!.ThirdPersonMeshesVisibleToLocalPlayer && hud != null && hud.canvas.enabled, seconds);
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
}

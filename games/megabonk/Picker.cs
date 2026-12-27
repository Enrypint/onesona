using System.Linq;
using HarmonyLib;
using Sona.Unity;
using UnityEngine;
using UnityEngine.Localization.Settings;
using UnityEngine.UI;

namespace Sona.Megabonk;

/// <summary>Shows the avatar menu over the game's own menus, with buttons like theirs.</summary>
static class Picker
{
    /// <summary>The last layer, which the game does not name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.13f, 0.1f, 0.16f);
    /// <summary>Unity counts a pixel as this much.</summary>
    const float Pixel = 0.05f;

    static MenuWindow? menu;
    static float findIn;
    /// <summary>The menu paused the run and lets it go on when it closes.</summary>
    static bool paused;
    static bool wheelOpen;

    public static void Update(float seconds)
    {
        if (menu == null)
        {
            // By the time that the characters are loaded, the menus are there, too.
            findIn -= seconds;
            if (findIn > 0) return;
            findIn = 0.5f;
            if (Wearer.Paint == null) return;
            Texts.Russian = LocalizationSettings.SelectedLocale.Identifier.Code.StartsWith("ru");
            var buttons = Object.FindObjectsOfType<MyButton>(true).Select(button => button.GetComponent<Button>()).Where(button => button != null);
            Menu.More = () => new[]
            {
                new Menu.Row(Texts.Pick("Do not send scores with an avatar", "Не отправлять счёт с аватаром"), Scores.AreHeld,
                    on => Engine.SetOption("holdScore", on), Texts.Pick("Sending scores with a mod can get you banned", "За отправку счёта с модом могут забанить")),
            };
            // Players see themselves here, so there is no doll at first. The other corners have the game's own displays.
            menu = new MenuWindow(new GameLook(buttons, Background), Wearer.Paint, StageLayer, "bottomRight", dollOn: false);
            menu.Shown += Resume;
            menu.Spun += open => wheelOpen = open;
        }

        UiManager ui = UiManager.Instance;
        PauseUi? pause = ui == null ? null : ui.pause;
        // The game frees the mouse in its menus and, a moment later, when it is paused.
        bool playing = Cursor.lockState == CursorLockMode.Locked && (pause == null || !pause.IsPaused());
        if (playing) menu.Show(false);
        if (playing && Keys.Pressed(Plugin.MenuKey.Value) && pause != null && pause.CanPause())
        {
            pause.Pause();
            paused = true;
            playing = false;
        }
        menu.Update(new Moment
        {
            Playing = playing,
            InMenu = !playing,
            Mouse = new Vector2(Input.GetAxisRaw("Mouse X"), Input.GetAxisRaw("Mouse Y")) / Pixel,
            Player = ui != null && ui.hud.activeInHierarchy && ui.hudGroup.alpha > 0 ? Wearer.Character : null,
        }, playing ? KeyCode.None : Plugin.MenuKey.Value, Plugin.WheelKey.Value, seconds);
    }

    static void Resume(bool open)
    {
        if (open || !paused) return;
        paused = false;
        UiManager ui = UiManager.Instance;
        // With Escape the game has gone on by itself.
        if (ui != null && ui.pause != null && ui.pause.IsPaused()) ui.pause.Resume();
    }

    [HarmonyPatch(typeof(PlayerInput), nameof(PlayerInput.ManualRotation))]
    static class Looking
    {
        static bool Prefix() => !wheelOpen;
    }

    /// <summary>All that a button of the mouse does here.</summary>
    [HarmonyPatch(typeof(PlayerInput), nameof(PlayerInput.MovementInput))]
    static class Aiming
    {
        static void Postfix(PlayerInput __instance) => __instance.aiming &= !wheelOpen;
    }
}

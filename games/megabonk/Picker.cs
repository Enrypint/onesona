using System.Linq;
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
    const float MouseSpeed = 0.1f;

    static readonly Doll Doll = new(StageLayer);

    static MenuWindow? menu;

    public static void Update(float seconds)
    {
        if (menu == null)
        {
            // The first character on screen brings the material, and by then the menus are there, too.
            if (Wearer.Paint == null) return;
            Texts.Russian = LocalizationSettings.SelectedLocale.Identifier.Code.StartsWith("ru");
            var buttons = Object.FindObjectsOfType<MyButton>(true).Select(button => button.GetComponent<Button>()).Where(button => button != null);
            string remark = Texts.Russian ? "Забеги с аватаром не попадают в таблицу лидеров." : "Runs with an avatar are kept off the leaderboards.";
            menu = new MenuWindow(new GameLook(buttons, Background), Wearer.Paint, StageLayer, remark);
            // Players see themselves here. The other corners have the game's own displays.
            Doll.AtFirst = (false, "bottomRight");
        }

        // The game frees the mouse in its menus and while it is paused.
        bool playing = Cursor.lockState == CursorLockMode.Locked;
        if (playing || (menu.IsOpen && Input.GetKeyDown(KeyCode.Escape))) menu.Show(false);
        else if (Input.GetKeyDown(Plugin.MenuKey.Value)) menu.Show(!menu.IsOpen);
        menu.Update(!playing, Plugin.MenuKey.Value, seconds);
        menu.Spin(playing && Input.GetKey(Plugin.WheelKey.Value), new Vector2(Input.GetAxisRaw("Mouse X"), Input.GetAxisRaw("Mouse Y")) * MouseSpeed, seconds);
        UiManager ui = UiManager.Instance;
        Doll.Update(Wearer.Character, playing && ui != null && ui.hud.activeInHierarchy && ui.hudGroup.alpha > 0, seconds);
    }
}

using System;
using System.Collections.Generic;
using System.Linq;
using Il2CppSLZ.Bonelab;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.Bonelab;

/// <summary>Sona's page in the game's preferences panel: avatars, toggles and settings, with the avatar next to them.</summary>
static class AvatarPage
{
    /// <summary>In units of the panel, which BoneLib's page fills with 1280 by 960.</summary>
    const float Width = 1200, Height = 860, ListWidth = 660, PictureLeft = 700, Top = 70;
    /// <summary>The cursor of the menu lies in the panel, so the page lies a little behind it.</summary>
    const float Behind = 2;
    const int Lines = 11;
    /// <summary>Hardly used by the game, and never where the preview stands.</summary>
    const int StageLayer = 1;
    static readonly string[] Tabs = { "title", "toggles", "settings" };

    static PreferencesPanelView? panel;
    static RectTransform? page;
    static PanelLook? look;
    static Preview? preview;
    static State? drawn;
    static int tab, first;

    public static void Open(PopUpMenuView menu)
    {
        menu._AddPreferencesMenu_b__61_0(); // What the game's own entry "Preferences" does.
        panel = menu.preferencesPanelView;
        panel.ALLOFF();
        look = new PanelLook(panel);
        page = Look.Box(panel.transform, 0, 0, Width, Height);
        page.pivot = Vector2.one / 2;
        page.localPosition = Vector3.forward * Behind;
        preview = new Preview(Materials.Of(People.Me!.avatar), StageLayer, (int)(Width - PictureLeft), (int)(Height - Top * 2));
        Draw();
    }

    public static void Update(float seconds)
    {
        if (preview == null) return;
        if (page == null || !page.gameObject.activeInHierarchy)
        {
            Close();
            return;
        }
        if (drawn != Engine.State) Draw();
        preview.Show(Engine.State.Avatar, seconds);
    }

    static void Close()
    {
        preview!.Dispose();
        preview = null;
        if (page != null) Object.Destroy(page.gameObject);
        if (panel != null) panel.PAGESELECT(panel.defaultPage);
    }

    static void Draw()
    {
        drawn = Engine.State;
        Look.Clear(page!);
        for (int i = 0; i < Tabs.Length; i++)
        {
            int target = i;
            look!.Press(page!, i * 300, 0, 290, Texts.Get(Tabs[i]), () => Turn(target, 0), tab == i);
        }
        look!.Press(page!, Width - 200, 0, 200, Texts.Get("close"), Close);
        Look.Box(page!, PictureLeft, Top, Width - PictureLeft, Height - Top * 2).gameObject.AddComponent<RawImage>().texture = preview!.Picture;
        look.Text(page!, 0, Height - look.RowHeight, Width, Menu.Note ?? Menu.RelayStatus, faint: true);

        List<Action<float>> lines = (tab == 0 ? Menu.Avatars.Select(Line) : tab == 1 ? Menu.Toggles.Select(Line) : Menu.Settings.Select(Line).Append(NpcLine())).ToList();
        float step = look.RowHeight + look.Gap;
        for (int i = first; i < Math.Min(first + Lines, lines.Count); i++) lines[i](Top + (i - first) * step);
        if (lines.Count > Lines) look.Press(page!, 0, Top + Lines * step, ListWidth, ">", () => Turn(tab, first + Lines < lines.Count ? first + Lines : 0));
    }

    static void Turn(int toTab, int toFirst)
    {
        (tab, first) = (toTab, toFirst);
        Draw();
    }

    static Action<float> Line(Menu.Choice choice) => y =>
    {
        if (choice.Usable) look!.Press(page!, 0, y, ListWidth, choice.Name, choice.Choose, choice.Chosen);
        else look!.Text(page!, 0, y, ListWidth, $"{choice.Name}: {choice.Detail}", faint: true);
    };

    static Action<float> Line(Menu.Row row) => Line(row.Label, row.Value, row.On, row.Step);

    /// <summary>A switch is one button. Anything else has a button for each direction.</summary>
    static Action<float> Line(string label, string value, bool? on, Action<int> step) => y =>
    {
        look!.Text(page!, 0, y, 310, label);
        if (on != null)
        {
            look.Press(page!, 320, y, 340, value, () => step(1), on.Value);
            return;
        }
        look.Press(page!, 320, y, 50, "<", () => step(-1));
        look.Text(page!, 375, y, 230, value, align: TextAnchor.MiddleCenter);
        look.Press(page!, 610, y, 50, ">", () => step(1));
    };

    static Action<float> NpcLine()
    {
        List<Menu.Choice> avatars = Menu.Avatars.Where(choice => choice.Usable).ToList();
        int worn = Math.Max(0, avatars.FindIndex(choice => choice.Id == Npcs.Avatar));
        return Line(Texts.Russian ? "Аватар для NPC" : "Avatar for NPCs", worn == 0 ? Texts.Get("off") : avatars[worn].Name, null,
            by => Npcs.Avatar = avatars[(worn + by + avatars.Count) % avatars.Count].Id);
    }
}

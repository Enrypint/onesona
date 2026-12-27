using System;
using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using Il2CppSLZ.Bonelab;
using Sona.Unity;
using UnityEngine;

namespace Sona.Bonelab;

/// <summary>Adds an entry to the game's radial menu. It leads to pages with everything that the wheel of other games has, with the size of the
/// player, and to <see cref="AvatarPage"/>.</summary>
[HarmonyPatch(typeof(PopUpMenuView), nameof(PopUpMenuView.Activate))]
static class Radial
{
    const int Places = 8;
    const float Dim = 0.5f;
    /// <summary>The game itself never uses the first of these. It fills the others as the player gets on, or while they hold a gun.</summary>
    static readonly PageItem.Directions[] Free =
    {
        PageItem.Directions.SOUTHEAST, PageItem.Directions.NORTHWEST, PageItem.Directions.WEST, PageItem.Directions.SOUTHWEST, PageItem.Directions.NORTHEAST, PageItem.Directions.NORTH,
    };

    readonly record struct Item(string Label, Action Press, bool IsOff = false);

    static PopUpMenuView? menu;
    static PageItem? ours;
    static Color usual;
    /// <summary>What the open page of ours lists, and where its "Back" leads.</summary>
    static (Func<IEnumerable<Item>> List, Action Back)? page;
    static int first;

    static Radial() => Engine.Changed += () =>
    {
        if (menu != null && page != null && menu.radialPageView.m_IsActivated) Draw();
    };

    static void Prefix(PopUpMenuView __instance)
    {
        // The game also comes here when the button that opened the menu is pressed again.
        if (!Engine.Running || __instance.m_IsActivated) return;
        PageView view = __instance.radialPageView;
        if (menu != __instance) (menu, usual) = (__instance, view.buttons[0].textMesh.color);
        Texts.Russian = Application.systemLanguage == SystemLanguage.Russian && view.buttons[0].textMesh.font.HasCharacter('Ж', true);
        page = null;
        Restore();

        Il2CppSystem.Collections.Generic.List<PageItem> items = view.m_HomePage.items;
        if (ours != null) items.Remove(ours);
        ours = null;
        var taken = new HashSet<PageItem.Directions>();
        foreach (PageItem item in items) taken.Add(item.direction);
        if (Free.All(taken.Contains)) return;
        ours = new PageItem(Texts.Pick("My avatar", "Мой аватар"), Free.First(place => !taken.Contains(place)), (Action)OpenMine);
        items.Add(ours);
    }

    static void OpenMine()
    {
        if (Engine.State.Avatar == "") AvatarPage.Open(menu!);
        else Open(Mine, () =>
        {
            page = null;
            Restore();
            Show(menu!.radialPageView.m_HomePage);
        });
    }

    static IEnumerable<Item> Mine()
    {
        yield return new Item(Texts.Get("title"), () => AvatarPage.Open(menu!));
        yield return new Item($"{Texts.Get("size")}: {Stature.Percent}% >", () => Open(Sizes, OpenMine));
        foreach (Item item in Items(Engine.State.Wheel)) yield return item;
    }

    static IEnumerable<Item> Sizes()
    {
        yield return new Item(Texts.Pick("Larger", "Больше"), () => Stature.Change(1));
        yield return new Item($"{Stature.Percent}%", () => { });
        yield return new Item(Texts.Pick("Smaller", "Меньше"), () => Stature.Change(-1));
        yield return new Item(Texts.Pick("Reset", "Сбросить"), Stature.Reset);
    }

    static IEnumerable<Item> Items(IEnumerable<Entry> entries) => entries.Select(entry => entry.Kind switch
    {
        "toggle" => new Item($"{entry.Name}: {Texts.Get(entry.On ? "on" : "off")}", () => Engine.Press(entry), !entry.On),
        "reaction" => new Item(entry.On ? $"{entry.Name}: {Texts.Get("on")}" : entry.Name, () => Engine.Press(entry)),
        _ => new Item(entry.Label, () => Open(() => Inside(entry), OpenMine)),
    });

    /// <summary>What a group has in it now. The entry that led there does not know what happened since.</summary>
    static IEnumerable<Item> Inside(Entry group) =>
        Items(Engine.State.Wheel.FirstOrDefault(entry => entry.Label == group.Label)?.Entries ?? Array.Empty<Entry>());

    static void Open(Func<IEnumerable<Item>> list, Action back)
    {
        (page, first) = ((list, back), 0);
        Draw(isNew: true);
    }

    /// <summary>Draws the open page in place. An answer to a press comes a frame later, with <see cref="Engine.Changed"/>.</summary>
    static void Draw(bool isNew = false)
    {
        (Func<IEnumerable<Item>> list, Action back) = page!.Value;
        List<Item> all = list().ToList();
        bool isLong = all.Count > Places - 1;
        int room = isLong ? Places - 2 : Places - 1;
        if (first >= all.Count) first = 0;
        List<Item> shown = all.Skip(first).Take(room).Prepend(new Item(Texts.Get("back"), back)).ToList();
        if (isLong) shown.Add(new Item(Texts.Get("more"), () =>
        {
            first += room;
            Draw(isNew: true);
        }));

        var items = new Il2CppSystem.Collections.Generic.List<PageItem>();
        int Place(int i) => i * Places / shown.Count;
        for (int i = 0; i < shown.Count; i++) items.Add(new PageItem(shown[i].Label, (PageItem.Directions)Place(i), shown[i].Press));
        var drawn = new Page { items = items };
        if (isNew) Show(drawn);
        else menu!.radialPageView.Render(drawn);
        Restore();
        for (int i = 0; i < shown.Count; i++)
        {
            if (shown[i].IsOff) menu!.radialPageView.buttons[Place(i)].textMesh.color = new Color(usual.r, usual.g, usual.b, usual.a * Dim);
        }
    }

    /// <summary>What the game does when the menu opens. Its own <see cref="PageView.ChangePage"/> switches the menu off and never on again.</summary>
    static void Show(Page page)
    {
        PageView view = menu!.radialPageView;
        view.StopAllCoroutines();
        view.Render(page);
        view.StartCoroutine(view.CoSummonAnimation());
    }

    static void Restore()
    {
        foreach (PageItemView button in menu!.radialPageView.buttons) button.textMesh.color = usual;
    }
}

using System;
using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using Il2CppSLZ.Bonelab;
using Sona.Unity;
using UnityEngine;
using Toggle = Sona.Unity.Toggle;

namespace Sona.Bonelab;

/// <summary>Adds two entries to the game's radial menu: one opens <see cref="AvatarPage"/>, the other shows the worn avatar's toggles.</summary>
[HarmonyPatch(typeof(PopUpMenuView), nameof(PopUpMenuView.Activate))]
static class Radial
{
    const int Places = 8;

    static readonly List<PageItem> Ours = new();

    /// <summary>The game adds and removes entries of its own, so ours look for a free place each time.</summary>
    static void Prefix(PopUpMenuView __instance)
    {
        if (!Engine.Running) return;
        PageView view = __instance.radialPageView;
        Texts.Russian = Application.systemLanguage == SystemLanguage.Russian && view.buttons[0].textMesh.font.HasCharacter('Ж', true);

        Il2CppSystem.Collections.Generic.List<PageItem> items = view.m_HomePage.items;
        Ours.ForEach(item => items.Remove(item));
        Ours.Clear();
        Add(Texts.Get("title"), () => AvatarPage.Open(__instance));
        if (Engine.State.Toggles.Count > 0) Add(Texts.Get("toggles"), () => view.ChangePage(Toggles()));

        void Add(string name, Action click)
        {
            var free = Enum.GetValues<PageItem.Directions>().ToHashSet();
            foreach (PageItem item in items) free.Remove(item.direction);
            if (free.Count == 0) return;
            Ours.Add(new PageItem(name, free.First(), click));
            items.Add(Ours[^1]);
        }
    }

    /// <summary>The first eight, as many as fit around the hand. The rest is on the page.</summary>
    static Page Toggles()
    {
        var page = new Page { items = new Il2CppSystem.Collections.Generic.List<PageItem>() };
        List<Toggle> toggles = Engine.State.Toggles.Take(Places).ToList();
        for (int i = 0; i < toggles.Count; i++)
        {
            Toggle toggle = toggles[i];
            page.items.Add(new PageItem(toggle.Name, (PageItem.Directions)(i * Places / toggles.Count), (Action)(() => Engine.Set(toggle, !toggle.On))));
        }
        return page;
    }
}

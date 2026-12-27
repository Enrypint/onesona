using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using Il2CppSLZ.Bonelab;
using Il2CppSLZ.UI;
using Sona.Unity;
using UnityEngine;
using Avatar = Il2CppSLZ.VRMK.Avatar;

namespace Sona.Bonelab;

/// <summary>Puts Sona's avatars at the beginning of the game's own list, in the Body Mall and in the hand menu. The game's list stays as it is:
/// only the page that is shown gets other lines, and a choice among the first ones is ours. Groups and favourites have the game's avatars
/// only, because the game saves those by names that it knows itself.</summary>
static class Mall
{
    static AvatarsPanelView? panel;
    static AvatarInfo? selected;
    static bool isMeasured;

    static List<AvatarInfo> Ours => Engine.Running ? Engine.State.Avatars.Where(avatar => avatar.Error == null).ToList() : new();

    /// <summary>The body in the mirror of the Body Mall and the avatar that it tries on, or null.</summary>
    public static (Avatar Body, string Id)? Fitting =>
        selected != null && panel != null && panel.previewAvatar != null && panel.previewAvatar.gameObject.activeInHierarchy ? (panel.previewAvatar, selected.Id) : null;

    /// <summary>Call when somebody tries an avatar on. Only then it is known how tall it is on this body.</summary>
    public static void Measure(Character character)
    {
        if (isMeasured || !character.Dressed) return;
        isMeasured = true;
        panel!.selectedTags.text = $"Height: {character.Height:0.00} m";
    }

    static void Choose(AvatarsPanelView view, AvatarInfo avatar)
    {
        if (view.favoritesMode) return;
        if (!view.isBodyMall)
        {
            Engine.Set("avatar", avatar.Id);
            return;
        }
        (panel, selected, isMeasured) = (view, avatar, false);
        // The game writes these in English, too.
        view.selectedTitle.text = avatar.Name;
        view.selectedPallet.text = "from: Sona";
        view.selectedAuthor.text = avatar.Authors == "" ? "" : $"by: {avatar.Authors}";
        view.selectedDescription.text = view.selectedTags.text = "";
        view.SwapReflectionAvatar(view.rigManager.AvatarCrate.Barcode);
    }

    /// <summary>Whoever chooses one of the game's avatars wants to see it.</summary>
    static void TakeOff()
    {
        if (Engine.Running && Engine.State.Avatar != "") Engine.Set("avatar", "");
    }

    [HarmonyPatch(typeof(AvatarsPanelView), nameof(AvatarsPanelView.ConfigureForAllAvatars))]
    static class Counting
    {
        static void Postfix(AvatarsPanelView __instance)
        {
            int lines = __instance.itemButtons.Length;
            __instance.numberOfPages = (Ours.Count + __instance.avatarCrates.Count + lines - 1) / lines;
        }
    }

    [HarmonyPatch(typeof(AvatarsPanelView), nameof(AvatarsPanelView.UpdatePageItems))]
    static class Listing
    {
        static bool Prefix(AvatarsPanelView __instance, int pageIdx, int maxItems)
        {
            List<AvatarInfo> ours = Ours;
            if (__instance.groupMode || ours.Count == 0) return true;
            for (int i = 0; i < maxItems; i++)
            {
                int at = pageIdx * maxItems + i, theirs = at - ours.Count;
                string? name = at < ours.Count ? ours[at].Name : theirs < __instance.avatarCrates.Count ? __instance.avatarCrates[theirs]?._title ?? "" : null;
                ButtonReferenceHolder line = __instance.itemButtons[i];
                line.gameObject.SetActive(name != null);
                if (name != null) line.tmp.text = name;
            }
            return false;
        }
    }

    [HarmonyPatch(typeof(AvatarsPanelView), nameof(AvatarsPanelView.SelectItem))]
    static class Selecting
    {
        static bool Prefix(AvatarsPanelView __instance, ref int idx, out bool __state)
        {
            // Among groups the first choice only opens one.
            __state = !__instance.groupMode || __instance.inGroup;
            if (__instance.groupMode) return true;
            List<AvatarInfo> ours = Ours;
            int at = __instance.currentPage * __instance.itemButtons.Length + idx;
            idx -= ours.Count;
            if (at >= ours.Count) return true;
            __state = false;
            Choose(__instance, ours[at]);
            return false;
        }

        static void Postfix(AvatarsPanelView __instance, bool __state)
        {
            if (!__state || __instance.favoritesMode) return;
            selected = null;
            if (!__instance.isBodyMall) TakeOff();
        }
    }

    [HarmonyPatch(typeof(AvatarsPanelView), nameof(AvatarsPanelView.ConfirmSelection))]
    static class Confirming
    {
        static bool Prefix(AvatarsPanelView __instance)
        {
            if (__instance.favoritesMode) return true;
            if (selected == null || !Engine.Running)
            {
                if (__instance.avatarSelection != null) TakeOff();
                return true;
            }
            Engine.Set("avatar", selected.Id);
            return false;
        }
    }
}

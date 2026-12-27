using System.Collections.Generic;
using HarmonyLib;
using Il2CppSLZ.Marrow;
using Il2CppSLZ.Marrow.Warehouse;
using Sona.Unity;
using UnityEngine;
using Avatar = Il2CppSLZ.VRMK.Avatar;

namespace Sona.Bonelab;

/// <summary>Makes the player larger or smaller for as long as they wear an avatar. The hands have to reach what they hold, so the game's own body
/// is scaled: the game measures every body when the player gets it, and finds out reach, weight and strength from that.</summary>
static class Stature
{
    const int Least = 50, Most = 200, Step = 10, Usual = 100;
    /// <summary>In seconds. A change of body is not cheap, so it waits until the player has pressed often enough.</summary>
    const float Patience = 0.6f;
    const string Option = "size";

    /// <summary>How large bodies are by themselves, by what identifies them.</summary>
    static readonly Dictionary<int, Vector3> Own = new();
    static (int, float) asked;
    static float changedAt;

    /// <summary>What the player chose for this game. The size in the common settings changes only what is seen, but this one how they play.</summary>
    public static int Percent => Engine.State.Option(Option, Usual);

    static float Scale => Engine.State.Avatar == "" ? 1 : Percent / 100f;

    public static void Change(int steps) => Set(Percent + steps * Step);

    public static void Reset() => Set(Usual);

    static void Set(int percent)
    {
        Engine.SetOption(Option, Mathf.Clamp(percent, Least, Most));
        changedAt = Time.unscaledTime;
    }

    /// <summary>Asks the game once for the same body again when the present one has the wrong size.</summary>
    public static void Update(RigManager me)
    {
        (int, float) wanted = (me.avatar.GetInstanceID(), Scale);
        if (asked == wanted || Time.unscaledTime < changedAt + Patience) return;
        asked = wanted;
        if (Fits(me.avatar) || !ScannableReference.IsValid(me.AvatarCrate)) return;
        me.SwapAvatarCrate(me.AvatarCrate.Barcode, true, null);
    }

    /// <summary>Gives a body the size that the player has now.</summary>
    public static void Fit(Avatar body)
    {
        if (!Fits(body)) body.transform.localScale = Own[body.GetInstanceID()] * Scale;
    }

    static bool Fits(Avatar body)
    {
        Vector3 now = body.transform.localScale;
        if (!Own.TryGetValue(body.GetInstanceID(), out Vector3 own)) Own[body.GetInstanceID()] = own = now;
        return (now - own * Scale).sqrMagnitude < 1e-6f;
    }

    /// <summary>Right after this the game measures the new body.</summary>
    [HarmonyPatch(typeof(RigManager), nameof(RigManager.SwitchAvatar))]
    static class Switching
    {
        static void Prefix(RigManager __instance, Avatar newAvatar)
        {
            if (Engine.Running && newAvatar != null && __instance == People.Me) Fit(newAvatar);
        }
    }
}

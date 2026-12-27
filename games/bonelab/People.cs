using System;
using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using Il2CppSLZ.Bonelab;
using Il2CppSLZ.Marrow;
using Sona.Unity;
using UnityEngine;
using UnityEngine.Rendering;
using Avatar = Il2CppSLZ.VRMK.Avatar;

namespace Sona.Bonelab;

/// <summary>Knows who wears an avatar: the player and their reflections, other players and some NPCs.</summary>
static class People
{
    /// <summary>By what identifies the body the game shows. Another BONELAB avatar is another body. Null for bodies that are not human.</summary>
    static readonly Dictionary<int, Body?> Bodies = new();
    static readonly HashSet<int> Here = new();
    /// <summary>The player's reflections that mirrors have shown since the last update.</summary>
    static readonly HashSet<int> Reflected = new();
    /// <summary>Other players whose bodies are not human.</summary>
    static readonly Cast Named = new();
    /// <summary>The player's own, which their reflections show, too.</summary>
    static readonly Wounds Wounds = new();
    static RigManager? wounded;
    /// <summary>The player's own.</summary>
    static Skeleton? bones;

    public static RigManager? Me => PlayerRefs.Instance == null ? null : PlayerRefs.Instance.PlayerRigManager;

    /// <summary>The player's whole avatar, of which they see only the shadow.</summary>
    public static Character? Shadow { get; private set; }

    /// <summary>The avatar over one of the game's bodies, or null.</summary>
    public static Character? Find(Avatar body) => body != null && Bodies.TryGetValue(body.GetInstanceID(), out Body? known) ? known?.Character : null;

    /// <summary>The same for an NPC.</summary>
    public static Character? Find(Npcs.Npc npc) => Bodies.TryGetValue(npc.Key, out Body? known) ? known?.Character : null;

    /// <summary>Call when the player comes back to life.</summary>
    public static void Heal() => Wounds.Clear();

    public static void Update(RigManager me, float seconds)
    {
        // Every level makes the player anew.
        if (wounded != me) Heal();
        wounded = me;
        Here.Clear();
        Here.UnionWith(Reflected);
        Reflected.Clear();
        List<(string Id, RigManager Rig, float Loudness)> others = Fusion.Others(me);
        Paint paint = Materials.Of(me.avatar);
        Body? own = Wear(me.avatar, seconds, skeleton =>
        {
            // The camera is inside the head, so a second, invisible body casts the shadow with the head on it.
            Character seen = Character.Me(skeleton, paint), shadow = Character.Me(skeleton, paint);
            (seen.Shadows, shadow.Shadows) = (ShadowCastingMode.Off, ShadowCastingMode.ShadowsOnly);
            bones = skeleton;
            return new[] { seen, shadow };
        }, Wounds);
        if (own != null) own.Character.View = Sight.View;
        Sight.Update(own != null && own.Character.Dressed ? bones : null, paint, own?.Character.Layer ?? 0, seconds);
        Shadow = own?.Whole;
        own?.Speak(Fusion.Loudness, seconds);
        if (own != null) Events.Watch(me, own.Character);

        foreach ((string id, RigManager rig, float loudness) in others)
        {
            Body? body = Wear(rig.avatar, seconds, skeleton => new[] { Character.Player(id, skeleton, paint) });
            if (body == null) Named.Name(rig.GetInstanceID(), id, rig.transform);
            else body.Speak(loudness, seconds);
        }
        Named.Sweep();

        foreach (Npcs.Npc npc in Npcs.Choose(me))
        {
            Body? body = Wear(npc.Key, npc.Brain.gameObject, npc.Human, seconds, skeleton => new[] { Character.Wearing(Npcs.Avatar, skeleton, paint) });
            if (body != null) npc.Report(body.Character);
        }

        if (Mall.Fitting is { } fitting)
        {
            Body? body = Wear(HashCode.Combine(fitting.Body.GetInstanceID(), fitting.Id), fitting.Body.gameObject, fitting.Body.animator, seconds,
                skeleton => new[] { Character.Wearing(fitting.Id, skeleton, paint) });
            if (body != null) Mall.Measure(body.Character);
        }

        if (Bodies.Count != Here.Count) Forget(_ => true);
    }

    static Body? Wear(Avatar avatar, float seconds, Func<Skeleton, Character[]> enter, Wounds? wounds = null) =>
        avatar == null ? null : Wear(avatar.GetInstanceID(), avatar.gameObject, avatar.animator, seconds, enter, wounds);

    static Body? Wear(int key, GameObject owner, Animator human, float seconds, Func<Skeleton, Character[]> enter, Wounds? wounds = null)
    {
        Here.Add(key);
        if (!Bodies.TryGetValue(key, out Body? body))
        {
            // Whoever wore this body before shows the game's own when they leave, so they have to go first.
            Forget(former => former?.Human == human);
            Bodies[key] = body = Body.Of(owner, human, enter, wounds ?? new Wounds());
        }
        body?.Update(seconds);
        return body;
    }

    static void Forget(Predicate<Body?> which)
    {
        foreach (int key in Bodies.Where(one => !Here.Contains(one.Key) && which(one.Value)).Select(one => one.Key).ToList())
        {
            Bodies[key]?.Dispose();
            Bodies.Remove(key);
        }
    }

    /// <summary>A mirror of this game shows a second body behind the glass, and only while somebody stands in front of it. The bones of that body
    /// are in their places right after this, and at no other time.</summary>
    [HarmonyPatch(typeof(Mirror), nameof(Mirror.LateUpdate))]
    static class Reflections
    {
        static void Postfix(Mirror __instance)
        {
            if (!Engine.Running || Me is not { } me || me.avatar == null || __instance.rigManager != me || __instance.Reflection == null) return;
            Engine.Try(() =>
            {
                Avatar reflection = __instance.Reflection;
                Paint paint = Materials.Of(me.avatar);
                Stature.Fit(reflection);
                Wear(reflection, Time.deltaTime, skeleton => new[] { Character.Me(skeleton, paint) }, Wounds)?.Speak(Fusion.Loudness, Time.deltaTime);
                Reflected.Add(reflection.GetInstanceID());
            });
        }
    }
}

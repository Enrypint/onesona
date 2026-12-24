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
    static readonly List<Mirror> Mirrors = new();
    /// <summary>Other players whose bodies are not human.</summary>
    static readonly Cast Named = new();

    public static RigManager? Me => PlayerRefs.Instance == null ? null : PlayerRefs.Instance.PlayerRigManager;

    public static void Update(RigManager me, float seconds)
    {
        Here.Clear();
        List<(string Id, RigManager Rig, float Loudness)> others = Fusion.Others(me);
        Paint paint = Materials.Of(me.avatar);
        Body? own = Wear(me.avatar, seconds, skeleton =>
        {
            // The camera is inside the head, so a second, invisible body casts the shadow with the head on it.
            Character seen = Character.Me(skeleton, paint), shadow = Character.Me(skeleton, paint);
            (seen.View, seen.Shadows, shadow.Shadows) = (View.Headless, ShadowCastingMode.Off, ShadowCastingMode.ShadowsOnly);
            return new[] { seen, shadow };
        });
        own?.Speak(Fusion.Loudness, seconds);
        if (own != null) Events.Watch(me, own.Character);

        foreach (Mirror mirror in Mirrors)
        {
            if (mirror != null && mirror.rigManager == me) Wear(mirror.Reflection, seconds, skeleton => new[] { Character.Me(skeleton, paint) })?.Speak(Fusion.Loudness, seconds);
        }
        Mirrors.Clear();

        foreach ((string id, RigManager rig, float loudness) in others)
        {
            Body? body = Wear(rig.avatar, seconds, skeleton => new[] { Character.Player(id, skeleton, paint) });
            if (body == null) Named.Name(rig.GetInstanceID(), id, rig.transform);
            else body.Speak(loudness, seconds);
        }
        Named.Sweep();

        foreach (Npcs.Npc npc in Npcs.Choose(me))
        {
            int key = HashCode.Combine(npc.Brain.GetInstanceID(), Npcs.Avatar);
            Body? body = Wear(key, npc.Brain.gameObject, npc.Human, seconds, skeleton => new[] { Character.Wearing(Npcs.Avatar, skeleton, paint) });
            if (body != null) npc.Report(body.Character);
        }

        if (Bodies.Count == Here.Count) return;
        foreach (int key in Bodies.Keys.Where(key => !Here.Contains(key)).ToList())
        {
            Bodies[key]?.Dispose();
            Bodies.Remove(key);
        }
    }

    static Body? Wear(Avatar avatar, float seconds, Func<Skeleton, Character[]> enter) =>
        avatar == null ? null : Wear(avatar.GetInstanceID(), avatar.gameObject, avatar.animator, seconds, enter);

    static Body? Wear(int key, GameObject owner, Animator human, float seconds, Func<Skeleton, Character[]> enter)
    {
        Here.Add(key);
        if (!Bodies.TryGetValue(key, out Body? body)) Bodies[key] = body = Body.Of(owner, human, enter);
        body?.Update(seconds);
        return body;
    }

    /// <summary>A mirror of this game shows a second body behind the glass, and only while somebody stands in front of it.</summary>
    [HarmonyPatch(typeof(Mirror), nameof(Mirror.LateUpdate))]
    static class Reflections
    {
        static void Postfix(Mirror __instance)
        {
            if (Engine.Running) Mirrors.Add(__instance);
        }
    }
}

using System;
using System.Collections.Generic;
using System.Linq;
using Il2CppSLZ.Marrow;
using Il2CppSLZ.Marrow.AI;
using Sona.Unity;
using UnityEngine;
using Object = UnityEngine.Object;

namespace Sona.Bonelab;

/// <summary>Chooses the human NPCs that wear an avatar, the nearest first.</summary>
static class Npcs
{
    /// <summary>Each avatar costs as much as the player's own, and in VR a late frame is felt.</summary>
    const int Most = 4;
    const float LookAgain = 1;
    const string Option = "npcAvatar";

    static readonly List<Npc> Chosen = new();
    static float lookAt;

    /// <summary>What they wear, or empty for their own look.</summary>
    public static string Avatar
    {
        get => Engine.State.Option(Option, "");
        set => Engine.SetOption(Option, value);
    }

    /// <summary>The one that a part of the game's belongs to, among those that wear an avatar.</summary>
    public static Npc? Of(Transform part) => Chosen.Find(npc => npc.Brain != null && part.IsChildOf(npc.Brain.transform));

    /// <summary>The game keeps dead and unused NPCs for later and switches them off meanwhile.</summary>
    public static List<Npc> Choose(RigManager me)
    {
        Chosen.RemoveAll(npc => Avatar == "" || npc.Brain == null || !npc.Brain.gameObject.activeInHierarchy);
        if (Avatar == "" || Chosen.Count == Most || Time.time < lookAt) return Chosen;
        lookAt = Time.time + LookAgain;
        Vector3 here = me.physicsRig.m_pelvis.position;
        Chosen.AddRange(Object.FindObjectsOfType<AIBrain>()
            .Where(brain => brain.puppetMaster != null && brain.behaviour != null && !Chosen.Any(npc => npc.Brain == brain))
            .Select(brain => new Npc(brain))
            .Where(npc => npc.Human != null && npc.Human.isHuman)
            .OrderBy(npc => (npc.Human.transform.position - here).sqrMagnitude)
            .Take(Most - Chosen.Count).ToList());
        return Chosen;
    }

    public sealed class Npc
    {
        public readonly AIBrain Brain;
        /// <summary>The bones that the NPC's skin hangs on. They follow its ragdoll, too.</summary>
        public readonly Animator Human;
        float health;

        /// <summary>What identifies the body. With another avatar it is another one.</summary>
        public int Key => HashCode.Combine(Brain.GetInstanceID(), Avatar);

        public Npc(AIBrain brain) => (Brain, Human, health) = (brain, brain.puppetMaster.targetAnimator, brain.behaviour.health.cur_hp);

        public void Report(Character character)
        {
            float now = Brain.behaviour.health.cur_hp;
            if (now < health) character.Report(Trigger.Damaged, (health - now) / Brain.behaviour.health.maxHitPoints);
            health = now;
            character.Report(Trigger.Dead, Brain.isDead);
        }
    }
}

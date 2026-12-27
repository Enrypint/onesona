using HarmonyLib;
using Il2CppSLZ.Combat;
using Il2CppSLZ.Marrow;
using Il2CppSLZ.Marrow.Combat;
using Il2CppSLZ.Marrow.Data;
using Il2CppSLZ.Marrow.PuppetMasta;
using Sona.Unity;
using UnityEngine;

namespace Sona.Bonelab;

/// <summary>Tells the avatar what happens to the player. Other players' computers report for them, through the relay. Everybody bleeds.</summary>
static class Events
{
    /// <summary>As a share of full health.</summary>
    const float LowHealth = 0.25f;
    /// <summary>How large wounds are, in metres from the middle to the edge, and the damage that makes the largest.</summary>
    const float SmallWound = 0.035f, LargeWound = 0.07f, LargeDamage = 3;

    static float damage;
    static bool dying, hit, wasAlive = true;
    static SubBehaviourHealth? victim;

    public static void Watch(RigManager me, Character body)
    {
        Health health = me.health;
        if (damage > 0) body.Report(Trigger.Damaged, damage / health.max_Health);
        damage = 0;
        if (health.deathIsImminent && !dying) body.Report(Trigger.Dying);
        dying = health.deathIsImminent;
        if (health.alive && !wasAlive) People.Heal();
        wasAlive = health.alive;
        body.Report(Trigger.Dead, !health.alive);
        body.Report(Trigger.LowHealth, health.alive && health.curr_Health < LowHealth * health.max_Health);

        if (hit) body.Report(Trigger.Attacking);
        hit = false;
        if (victim is { cur_hp: <= 0 })
        {
            body.Report(Trigger.Killing);
            victim = null;
        }
    }

    /// <summary>The game marks hits on bodies by where they are on its own meshes, which avatars do not have. They get blood of their own at the
    /// same moments: when something goes through the skin, and once for all the pellets of a shot.</summary>
    static void Bleed(Character? body, Attack attack)
    {
        const AttackType sharp = AttackType.Piercing | AttackType.Slicing | AttackType.Stabbing;
        if (body == null || attack.backFacing || attack.OrderInPool > 0 || (attack.attackType & sharp) == 0) return;
        body.Hit(attack.origin, -attack.normal, Mathf.Lerp(SmallWound, LargeWound, attack.damage / LargeDamage), attack.attackType != AttackType.Piercing);
    }

    /// <summary>A part of a player's body.</summary>
    [HarmonyPatch(typeof(PlayerDamageReceiver), nameof(PlayerDamageReceiver.ReceiveAttack))]
    static class PlayerWounded
    {
        static void Prefix(PlayerDamageReceiver __instance, Attack attack)
        {
            if (Engine.Running && __instance.health != null && __instance.health._rigManager != null) Bleed(People.Find(__instance.health._rigManager.avatar), attack);
        }
    }

    /// <summary>A part of an NPC's body.</summary>
    [HarmonyPatch(typeof(VisualDamageReceiver), nameof(VisualDamageReceiver.ReceiveAttack))]
    static class NpcWounded
    {
        static void Prefix(VisualDamageReceiver __instance, Attack attack)
        {
            if (Engine.Running && Npcs.Of(__instance.transform) is { } npc) Bleed(People.Find(npc), attack);
        }
    }

    /// <summary>In multiplayer every player in the level has such a health.</summary>
    [HarmonyPatch(typeof(Player_Health), nameof(Player_Health.TAKEDAMAGE))]
    static class Hurt
    {
        static void Postfix(Player_Health __instance, float damage)
        {
            if (Engine.Running && __instance._rigManager == People.Me) Events.damage += damage;
        }
    }

    [HarmonyPatch(typeof(SubBehaviourHealth), nameof(SubBehaviourHealth.TakeDamage))]
    static class NpcHurt
    {
        static void Prefix(SubBehaviourHealth __instance, Attack attack)
        {
            if (!Engine.Running || __instance.cur_hp <= 0 || attack.proxy == null || attack.proxy.root == null) return;
            if (attack.proxy.root.GetComponentInParent<RigManager>() != People.Me) return;
            hit = true;
            victim = __instance;
        }
    }
}

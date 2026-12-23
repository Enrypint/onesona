using HarmonyLib;
using Il2CppSLZ.Marrow;
using Il2CppSLZ.Marrow.Combat;
using Il2CppSLZ.Marrow.PuppetMasta;
using Sona.Unity;

namespace Sona.Bonelab;

/// <summary>Tells the avatar what happens to the player. Other players' computers report for them, through the relay.</summary>
static class Events
{
    /// <summary>As a share of full health.</summary>
    const float LowHealth = 0.25f;

    static float damage;
    static bool dying, hit;
    static SubBehaviourHealth? victim;

    public static void Watch(RigManager me, Character body)
    {
        Health health = me.health;
        if (damage > 0) body.Report(Trigger.Damaged, damage / health.max_Health);
        damage = 0;
        if (health.deathIsImminent && !dying) body.Report(Trigger.Dying);
        dying = health.deathIsImminent;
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

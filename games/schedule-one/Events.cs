using System;
using System.Linq;
using System.Reflection;
using HarmonyLib;
using Il2CppScheduleOne.Combat;
using Il2CppScheduleOne.NPCs;
using Il2CppScheduleOne.PlayerScripts;
using Sona.Unity;

namespace Sona.ScheduleOne;

/// <summary>Tells the avatar what happens to the player. Other players' computers report for them, through the relay.</summary>
static class Events
{
    const float FullHealth = 100;

    static bool hit;
    static NPC? victim;

    public static void Watch(Player me, Character body)
    {
        body.Watch(me.Health.CurrentHealth / FullHealth, me.Health.IsAlive);
        body.Report(Trigger.Sleeping, me.IsSleeping || me.IsUnconscious);

        if (hit) body.Report(Trigger.Attacking);
        hit = false;
        // The host decides who dies, so it can take a moment until this computer knows.
        if (victim != null && Down(victim))
        {
            body.Report(Trigger.Killing);
            victim = null;
        }
    }

    static bool Down(NPC npc) => npc.Health.IsDead || npc.Health.IsKnockedOut;

    /// <summary>Every punch, blow, shot and collision that reaches an NPC.</summary>
    [HarmonyPatch]
    static class Impacts
    {
        /// <summary>The networking library ends the name with a number that depends on the parameters.</summary>
        static MethodBase TargetMethod() => typeof(NPC).GetMethods().Single(method => method.Name.StartsWith("RpcLogic___ReceiveImpact_", StringComparison.Ordinal));

        static void Prefix(NPC __instance, Impact __0)
        {
            if (!Engine.Running || !__0.IsPlayerImpact(out Player attacker) || attacker != Player.Local || Down(__instance)) return;
            hit = true;
            victim = __instance;
        }
    }
}

using System;
using HarmonyLib;
using Il2CppSLZ.Marrow;
using MelonLoader;
using Sona.Unity;
using UnityEngine;

[assembly: MelonInfo(typeof(Sona.Bonelab.Mod), "Sona", "0.1.0", "Onesona")]
[assembly: MelonGame("Stress Level Zero", "BONELAB")]
[assembly: MelonOptionalDependencies("LabFusion")]
[assembly: HarmonyDontPatchAll]

namespace Sona.Bonelab;

/// <summary>Where MelonLoader starts Sona and the game calls it every frame.</summary>
public sealed class Mod : MelonMod
{
    public override void OnInitializeMelon()
    {
        if (!Engine.Start("bonelab", LoggerInstance.Msg)) return;
        Menu.FollowsBodies = true;
        Doll.AtFirst = (true, "topLeft");
        // One by one, so that an update of the game that takes something away does not take everything.
        foreach (Type type in AccessTools.GetTypesFromAssembly(MelonAssembly.Assembly))
        {
            try
            {
                HarmonyInstance.CreateClassProcessor(type).Patch();
            }
            catch (Exception error)
            {
                LoggerInstance.Warning($"{type.Name} does not fit this version of the game: {error.Message}");
            }
        }
    }

    public override void OnUpdate() => Monitor.Watch();

    public override void OnDeinitializeMelon() => Engine.Stop();
}

/// <summary>Only after this has the game put the player's hands where the controllers are.</summary>
[HarmonyPatch(typeof(RigManager), nameof(RigManager.LateUpdate))]
static class EveryFrame
{
    static void Postfix(RigManager __instance)
    {
        if (!Engine.Running || __instance != People.Me || __instance.avatar == null) return;
        Engine.Frame(() =>
        {
            Stature.Update(__instance);
            People.Update(__instance, Time.deltaTime);
            Monitor.Update(Time.unscaledDeltaTime);
            AvatarPage.Update(Time.unscaledDeltaTime);
        });
    }
}

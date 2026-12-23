using HarmonyLib;
using Il2CppSLZ.Marrow;
using MelonLoader;
using Sona.Unity;
using UnityEngine;

[assembly: MelonInfo(typeof(Sona.Bonelab.Mod), "Sona", "0.1.0", "Onesona contributors")]
[assembly: MelonGame("Stress Level Zero", "BONELAB")]
[assembly: MelonOptionalDependencies("LabFusion")]

namespace Sona.Bonelab;

/// <summary>Where MelonLoader starts Sona and the game calls it every frame.</summary>
public sealed class Mod : MelonMod
{
    public override void OnInitializeMelon() => Engine.Start("bonelab", LoggerInstance.Msg);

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
            People.Update(__instance, Time.deltaTime);
            AvatarPage.Update(Time.unscaledDeltaTime);
        });
    }
}

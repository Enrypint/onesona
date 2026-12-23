using System;
using BepInEx;
using BepInEx.Configuration;
using BepInEx.Unity.IL2CPP;
using HarmonyLib;
using Sona.Unity;
using UnityEngine;

namespace Sona.Megabonk;

/// <summary>Where BepInEx starts Sona.</summary>
[BepInPlugin("dev.sona.megabonk", "Sona", "0.1.0")]
public sealed class Plugin : BasePlugin
{
    internal static ConfigEntry<KeyCode> MenuKey = null!, WheelKey = null!;

    /// <summary>Unity is not ready yet. Everything that touches it waits for <see cref="Heartbeat"/>.</summary>
    public override void Load()
    {
        MenuKey = Config.Bind("Keys", "Menu", KeyCode.F7);
        WheelKey = Config.Bind("Keys", "Wheel", KeyCode.Z);
        if (!Engine.Start("megabonk", Log.LogInfo)) return;
        new Harmony("dev.sona.megabonk").PatchAll();
        AddComponent<Heartbeat>();
    }
}

/// <summary>Lives in the game and calls Sona every frame, after the game has animated the player.</summary>
sealed class Heartbeat : MonoBehaviour
{
    public Heartbeat(IntPtr pointer) : base(pointer) { }

    void LateUpdate() => Engine.Frame(() =>
    {
        Wearer.Update(Time.deltaTime);
        Picker.Update(Time.unscaledDeltaTime);
    });

    void OnApplicationQuit() => Engine.Stop();
}

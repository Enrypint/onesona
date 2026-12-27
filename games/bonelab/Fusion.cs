using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using Il2CppSLZ.Marrow;
using LabFusion.Entities;
using LabFusion.Network;
using LabFusion.Player;
using LabFusion.Voice;
using MelonLoader;
using Sona.Unity;

namespace Sona.Bonelab;

/// <summary>Finds other players through LabFusion, the multiplayer mod, if it is installed. Only <see cref="Ask"/> may name its types.</summary>
static class Fusion
{
    static readonly List<(string Id, RigManager Rig, float Loudness)> Nobody = new();
    static bool? installed;

    public static bool IsInstalled => installed ??= MelonBase.RegisteredMelons.Any(melon => melon.MelonAssembly.Assembly.GetName().Name == "LabFusion");

    /// <summary>How loud the player on this computer speaks, from 0 to 1.</summary>
    public static float Loudness { get; private set; }

    public static List<(string Id, RigManager Rig, float Loudness)> Others(RigManager me) => IsInstalled ? Ask(me) : Nobody;

    [MethodImpl(MethodImplOptions.NoInlining)]
    static List<(string Id, RigManager Rig, float Loudness)> Ask(RigManager me)
    {
        Engine.Online(NetworkInfo.HasServer ? PlayerIDManager.LocalPlatformID.ToString() : null);
        Loudness = 0;
        if (!NetworkInfo.HasServer) return Nobody;
        var others = new List<(string, RigManager, float)>();
        foreach (NetworkPlayer player in NetworkPlayer.Players)
        {
            if (!player.HasRig) continue;
            // LabFusion opens the jaw of the game's own body this far.
            float loudness = player.JawFlapper.GetAngle() / JawFlapper.MaxAngle;
            if (player.RigRefs.RigManager == me) Loudness = loudness;
            else others.Add((player.PlayerID.PlatformID.ToString(), player.RigRefs.RigManager, loudness));
        }
        return others;
    }
}

using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using Il2CppSLZ.Marrow;
using LabFusion.Entities;
using LabFusion.Network;
using LabFusion.Player;
using MelonLoader;
using Sona.Unity;

namespace Sona.Bonelab;

/// <summary>Finds other players through LabFusion, the multiplayer mod, if it is installed. Only <see cref="Ask"/> may name its types.</summary>
static class Fusion
{
    static readonly List<(string Id, RigManager Rig)> Nobody = new();
    static bool? installed;

    public static List<(string Id, RigManager Rig)> Others(RigManager me)
    {
        installed ??= MelonBase.RegisteredMelons.Any(melon => melon.MelonAssembly.Assembly.GetName().Name == "LabFusion");
        return installed.Value ? Ask(me) : Nobody;
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    static List<(string Id, RigManager Rig)> Ask(RigManager me)
    {
        Engine.Online(NetworkInfo.HasServer ? PlayerIDManager.LocalPlatformID.ToString() : null);
        if (!NetworkInfo.HasServer) return Nobody;
        var others = new List<(string, RigManager)>();
        foreach (NetworkPlayer player in NetworkPlayer.Players)
        {
            if (player.HasRig && player.RigRefs.RigManager != me) others.Add((player.PlayerID.PlatformID.ToString(), player.RigRefs.RigManager));
        }
        return others;
    }
}

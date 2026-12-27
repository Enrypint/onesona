using Sona.Unity;
using UnityEngine;

namespace Sona.Bonelab;

/// <summary>The doll in a corner of the game's window on the monitor, for those who watch and for recordings. Unity never shows a layer of
/// this kind in the headset.</summary>
static class Monitor
{
    /// <summary>The same as for <see cref="AvatarPage"/>.</summary>
    public const int StageLayer = 1;

    static Doll? doll;
    static int seen;

    /// <summary>Call every frame after the player. A monitor shows fewer pictures than a headset, so every second one is enough.</summary>
    public static void Update(float seconds)
    {
        seen = Time.frameCount;
        if (seen % 2 == 0) (doll ??= new Doll(StageLayer)).Update(People.Shadow, seconds * 2);
    }

    /// <summary>Call every frame, also while a level loads and there is no player.</summary>
    public static void Watch()
    {
        if (Time.frameCount > seen + 1) doll?.Update(null, 0);
    }
}

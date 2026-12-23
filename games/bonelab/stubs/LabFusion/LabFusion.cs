using System.Collections.Generic;
using Il2CppSLZ.Marrow;
using LabFusion.Player;

namespace LabFusion.Network
{
    public static class NetworkInfo
    {
        public static extern bool HasServer { get; }
    }
}

namespace LabFusion.Player
{
    public static class PlayerIDManager
    {
        public static extern ulong LocalPlatformID { get; }
    }

    public class PlayerID
    {
        public extern ulong PlatformID { get; }
    }
}

namespace LabFusion.Entities
{
    public class NetworkPlayer
    {
        public static readonly HashSet<NetworkPlayer> Players = null;

        public extern PlayerID PlayerID { get; }
        public extern RigRefs RigRefs { get; }
        public extern bool HasRig { get; }
    }

    public class RigRefs
    {
        public extern RigManager RigManager { get; }
    }
}

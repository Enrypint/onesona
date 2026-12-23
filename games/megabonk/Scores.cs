using Assets.Scripts.Steam;
using HarmonyLib;

namespace Sona.Megabonk;

/// <summary>Keeps runs with an avatar off the leaderboards. An avatar gives no advantage, but players report bans for scores sent with
/// mods. The game's own check for mods and the player's upload setting stay as they are.</summary>
[HarmonyPatch]
static class Scores
{
    static bool MaySend => !Wearer.ChangedThisRun;

    [HarmonyPrefix, HarmonyPatch(typeof(Leaderboards), nameof(Leaderboards.UploadScore))]
    static bool Upload() => MaySend;

    [HarmonyPrefix, HarmonyPatch(typeof(SteamLeaderboardsManagerNew), nameof(SteamLeaderboardsManagerNew.QueueLeaderboardUpload))]
    static bool Queue() => MaySend;

    [HarmonyPrefix, HarmonyPatch(typeof(SteamLeaderboardsManagerNew), nameof(SteamLeaderboardsManagerNew.UploadLeaderboardScore))]
    static bool Send() => MaySend;
}

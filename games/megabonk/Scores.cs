using Assets.Scripts.Steam;
using HarmonyLib;
using Sona.Unity;

namespace Sona.Megabonk;

/// <summary>Keeps runs with an avatar off the leaderboards until the player wants them there. An avatar gives no advantage, but the game may
/// take any score with mods for cheating. Its own check for mods and the player's upload setting stay as they are.</summary>
[HarmonyPatch]
static class Scores
{
    public static bool AreHeld => Engine.State.Option("holdScore", true);

    static bool MaySend => !Wearer.ChangedThisRun || !AreHeld;

    [HarmonyPrefix, HarmonyPatch(typeof(Leaderboards), nameof(Leaderboards.UploadScore))]
    static bool Upload() => MaySend;

    [HarmonyPrefix, HarmonyPatch(typeof(SteamLeaderboardsManagerNew), nameof(SteamLeaderboardsManagerNew.QueueLeaderboardUpload))]
    static bool Queue() => MaySend;

    [HarmonyPrefix, HarmonyPatch(typeof(SteamLeaderboardsManagerNew), nameof(SteamLeaderboardsManagerNew.UploadLeaderboardScore))]
    static bool Send() => MaySend;
}

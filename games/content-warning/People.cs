using HarmonyLib;
using Sona.Unity;
using Steamworks;
using UnityEngine;

namespace Sona.ContentWarning;

/// <summary>Knows who wears an avatar: every diver, alive or dead. The game moves the bodies with physics and hangs items on their hands, so
/// the avatars' joints stay where the divers' joints are. The cameras that players carry film the avatars, too.</summary>
static class People
{
    /// <summary>What belongs to one player.</summary>
    const int Body = 0, Inside = 1;
    /// <summary>Of the game's own measure of the microphone.</summary>
    const float Silence = 0.01f;

    static readonly Cast Cast = new();
    static Paint? paint;
    static string? name;

    public static Paint Paint => paint ??= Sona.Unity.Paint.Universal();

    /// <summary>The player's whole body, of which they see the shadow.</summary>
    public static Character? Me { get; private set; }

    /// <summary>While the menu is open.</summary>
    public static bool Frozen;
    public static bool WheelOpen;

    public static void Update(float seconds)
    {
        Me = null;
        Player me = Player.localPlayer;
        if (me == null) name = null;
        else name ??= Id(me);
        Engine.Online(name);
        if (PlayerHandler.instance != null)
        {
            foreach (Player player in PlayerHandler.instance.players)
            {
                if (player != null && !player.ai && player.refs.bodyMeshRenderer != null) Update(player, player == me, seconds);
            }
        }
        Cast.Sweep();
    }

    static void Update(Player player, bool isMe, float seconds)
    {
        int id = player.GetInstanceID();
        Character? body = Cast.Find(id, Body);
        if (body == null)
        {
            string? theirs = isMe ? null : Id(player);
            if (!isMe && theirs == null) return;
            body = Cast.Add(id, Body, Enter(player, theirs));
            // The suit, the visor with its face, and the hat, which can change.
            body.Replace(player.refs.rigRoot, part => part.GetComponentInParent<ItemInstance>() != null);
        }
        body.Follow(player.refs.bodyMeshRenderer);
        body.Watch(player.data.health / Player.PlayerData.maxHealth, !player.data.dead);
        body.Report(Trigger.Sleeping, player.data.currentBed != null && !player.data.dead);
        body.Speak(player.data.dead ? 0 : player.data.microphoneValue, Silence, seconds);
        if (isMe)
        {
            Me = body;
            Character? inside = Cast.Find(id, Inside);
            if (inside == null)
            {
                inside = Cast.Add(id, Inside, Enter(player, null));
                inside.View = View.Open;
            }
            inside.LookOut(body, !player.data.dead, seconds);
        }
        body.Update(seconds);
    }

    /// <summary>Without a name it is the player on this computer.</summary>
    static Character Enter(Player player, string? name)
    {
        var skeleton = new Skeleton(player.refs.bodyMeshRenderer, Name);
        return name == null ? Character.Me(skeleton, Paint) : Character.Player(name, skeleton, Paint);
    }

    static string? Id(Player player) =>
        player.refs.view != null && player.refs.view.Owner != null && SteamAvatarHandler.TryGetSteamIDForPlayer(player.refs.view.Owner, out CSteamID id) ? id.ToString() : null;

    static string Name(Transform bone) => bone.TryGetComponent(out Bodypart part) ? Skeleton.NameOfPart(part.bodypartType.ToString()) : bone.name;

    /// <summary>The game samples the keys and the mouse here, and forgets them when it must not listen.</summary>
    [HarmonyPatch(typeof(Player.PlayerInput), nameof(Player.PlayerInput.SampeInput))]
    static class Listening
    {
        static void Postfix(Player.PlayerInput __instance)
        {
            if (Frozen) __instance.ResetInput();
            if (!WheelOpen) return;
            __instance.lookInput = Vector2.zero;
            __instance.clickWasPressed = __instance.clickIsPressed = __instance.clickWasReleased = false;
            __instance.aimWasPressed = __instance.aimIsPressed = false;
        }
    }

    /// <summary>Items ask here before they listen to anything else, such as the camera to the wheel of the mouse.</summary>
    [HarmonyPatch(typeof(Player), nameof(Player.HasLockedInput))]
    static class Locked
    {
        static void Postfix(ref bool __result) => __result |= WheelOpen;
    }

    /// <summary>Escape closes the wheel.</summary>
    [HarmonyPatch(typeof(EscapeMenu), nameof(EscapeMenu.Toggle))]
    static class Escape
    {
        static bool Prefix() => !WheelOpen;
    }
}

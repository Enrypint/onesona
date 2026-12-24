using System.Linq;
using Sona.Unity;
using UnityEngine;
using Wearer = Sona.Unity.Character;

namespace Sona.Valheim;

/// <summary>Knows who wears an avatar: every Viking, and what is left of the player on this computer.</summary>
static class People
{
    /// <summary>What belongs to one player.</summary>
    const int Body = 0, Remains = 1;

    static readonly Cast Cast = new();
    static Paint? paint;
    static string? name;
    static bool attacking;

    public static Paint Paint => paint ??= Sona.Unity.Paint.BuiltIn();

    public static Wearer? Me { get; private set; }

    public static void Update(float seconds)
    {
        Me = null;
        Player me = Player.m_localPlayer;
        // Between death and the next life there is no player, but the others are still there.
        if (ZNet.instance == null) name = null;
        else if (me != null) name ??= Id(me);
        Engine.Online(name);
        foreach (Player player in Player.GetAllPlayers()) Update(player, player == me, seconds);
        if (me != null) Report(me);
        Cast.Sweep();
    }

    static void Update(Player player, bool isMe, float seconds)
    {
        int id = player.GetInstanceID();
        SkinnedMeshRenderer skin = player.m_visEquipment.m_bodyModel;
        Wearer? body = Cast.Find(id, Body);
        if (body == null)
        {
            string? theirs = isMe ? null : Id(player);
            if (!isMe && theirs == null) return;
            body = Cast.Add(id, Body, isMe ? Wearer.Me(Bones(player), Paint) : Wearer.Player(theirs!, Bones(player), Paint));
            Equip(body, player.m_visEquipment, player.m_visual);
        }
        body.Follow(skin);
        body.Watch(player.GetHealthPercentage(), !player.IsDead());
        body.Report(Trigger.Sleeping, player.IsSleeping());
        body.Update(seconds);
        if (!isMe) return;

        Me = body;
        // The game tells only their own computer which corpse belongs to a player.
        if (player.m_ragdoll == null || player.m_ragdoll.m_mainModel is not SkinnedMeshRenderer left) return;
        Wearer? remains = Cast.Find(player.m_ragdoll.GetInstanceID(), Remains);
        if (remains == null)
        {
            remains = Cast.Add(player.m_ragdoll.GetInstanceID(), Remains, Wearer.Me(new Skeleton(Bones(player), player.m_ragdoll.transform, left, loose: true), Paint));
            remains.Replace(player.m_ragdoll.gameObject);
        }
        remains.Follow(left);
        remains.Report(Trigger.Dead, true);
        remains.Update(seconds);
    }

    /// <summary>What the hands hold and what hangs on the back stays, and moves with the avatar. Clothes, hair and beard are the Viking's.</summary>
    static void Equip(Wearer body, VisEquipment gear, GameObject viking)
    {
        body.Carry(Bone.LeftHand, gear.m_leftHand);
        body.Carry(Bone.RightHand, gear.m_rightHand);
        Transform[] places = { gear.m_backShield, gear.m_backMelee, gear.m_backTwohandedMelee, gear.m_backBow, gear.m_backTool, gear.m_backAtgeir };
        foreach (Transform place in places)
        {
            if (place != null) body.Carry(Bone.Chest, place);
        }
        places = places.Append(gear.m_leftHand).Append(gear.m_rightHand).ToArray();
        body.Replace(viking, part =>
        {
            if (part is ParticleSystemRenderer) return true;
            foreach (Transform place in places)
            {
                if (place != null && part.transform.IsChildOf(place)) return true;
            }
            return false;
        });
    }

    static Skeleton Bones(Player player) => new(player.m_visual.transform, new[] { player.m_visEquipment.m_bodyModel });

    /// <summary>The name of a player on their platform, for example Steam. It takes a moment until the server has sent it.</summary>
    static string? Id(Player player)
    {
        if (ZNet.instance == null) return null;
        foreach (ZNet.PlayerInfo info in ZNet.instance.GetPlayerList())
        {
            if (info.m_characterID == player.GetZDOID()) return info.m_userInfo.m_id.ToString();
        }
        return null;
    }

    static void Report(Player me)
    {
        if (me.InAttack() && !attacking) Me?.Report(Trigger.Attacking);
        attacking = me.InAttack();
    }
}

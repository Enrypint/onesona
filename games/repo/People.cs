using System.Collections.Generic;
using System.Linq;
using Sona.Unity;
using UnityEngine;
using UnityEngine.Rendering;

namespace Sona.Repo;

/// <summary>Knows who wears an avatar: every robot, and the heads that stay when one breaks.</summary>
static class People
{
    /// <summary>From the shoulder to where a robot holds its torch.</summary>
    const float ArmLength = 0.513f;
    /// <summary>Of an avatar whose head is all that is left.</summary>
    const float Height = 1.5f;

    /// <summary>What belongs to one player.</summary>
    const int Body = 0, Remains = 1;

    static readonly Cast Cast = new();
    static Paint? paint;
    static bool told;

    public static Paint Paint => paint ??= Sona.Unity.Paint.BuiltIn();

    /// <summary>The player's own robot, of which they see the shadow.</summary>
    public static Character? Me { get; private set; }

    public static void Update(float seconds)
    {
        Me = null;
        PlayerAvatar me = PlayerAvatar.instance;
        Engine.Online(me == null || string.IsNullOrEmpty(me.steamID) || SemiFunc.MenuLevel() ? null : me.steamID);
        if (me != null)
        {
            foreach (PlayerAvatar player in SemiFunc.PlayerGetList())
            {
                if (player != null && (player == me || !string.IsNullOrEmpty(player.steamID))) Update(player, player == me, seconds);
            }
        }
        Cast.Sweep();
    }

    static void Update(PlayerAvatar player, bool isMe, float seconds)
    {
        PlayerAvatarVisuals visuals = player.playerAvatarVisuals;
        Character? body = Cast.Find(player.GetInstanceID(), Body);
        if (body == null && visuals != null && !player.isCrouching && !player.isTumbling && !player.deadSet)
        {
            // Only a robot that stands tells how high its parts are.
            body = Cast.Add(player.GetInstanceID(), Body, Enter(isMe, player, Bones(visuals)));
            body.Replace(visuals.meshParent);
        }
        if (body == null)
        {
            if (!isMe) Cast.Name(player.GetInstanceID(), player.steamID, player.transform);
        }
        else if (visuals != null)
        {
            body.Layer = visuals.meshParent.layer;
            body.Shadows = isMe ? visuals.localVisibility : ShadowCastingMode.On;
            body.Visible = visuals.meshParent.activeInHierarchy && !player.deadSet;
            body.Watch((float)player.playerHealth.health / player.playerHealth.maxHealth, !player.deadSet);
            body.Speak(player.voiceChat != null && player.voiceChat.isTalking ? player.voiceChat.clipLoudness : 0, 0, seconds);
            body.Walk(!player.isGrounded, seconds);
            body.Update(seconds);
            if (isMe) Me = body;
        }

        PlayerDeathHead head = player.playerDeathHead;
        if (head == null || !head.triggered) return;
        Character? remains = Cast.Find(head.GetInstanceID(), Remains);
        if (remains == null)
        {
            remains = Cast.Add(head.GetInstanceID(), Remains, Enter(isMe, player, new Skeleton(head.transform, Height)));
            remains.HeadAt = head.meshHeadParent.transform;
            remains.Replace(head.meshParent);
        }
        remains.Layer = head.meshParent.layer;
        remains.Visible = head.meshParent.activeInHierarchy;
        remains.Report(Trigger.Dead, true);
        remains.Update(seconds);
    }

    static Character Enter(bool isMe, PlayerAvatar player, Skeleton skeleton) =>
        isMe ? Character.Me(skeleton, Paint) : Character.Player(player.steamID, skeleton, Paint);

    /// <summary>A robot is a chain of stiff parts. All of them rest without a turn, facing forward, and so do the arms, which stretch out in
    /// front. The engine wants to know how arms hang. The legs are left out, so the engine moves them: the robot's two short pieces are unlike any.</summary>
    static Skeleton Bones(PlayerAvatarVisuals visuals)
    {
        Transform root = visuals.transform;
        Vector3 At(Transform part) => root.InverseTransformPoint(part.position);
        Transform hips = visuals.bodyTopUpTransform;
        while (hips.name != "ANIM BODY BOT" && hips.parent != root) hips = hips.parent;

        var joints = new List<(Bone, Transform, Matrix4x4)>
        {
            (Bone.Hips, hips, Matrix4x4.Translate(At(hips))),
            (Bone.Chest, visuals.bodyTopSideTransform, Matrix4x4.Translate(At(visuals.bodyTopSideTransform))),
            (Bone.Head, visuals.headSideTransform, Matrix4x4.Translate(At(visuals.headSideTransform))),
        };
        Quaternion hanging = Quaternion.Euler(90, 0, 0);
        foreach ((Bone arm, Bone hand, Transform shoulder) in new[]
        {
            (Bone.LeftUpperArm, Bone.LeftHand, visuals.GetComponentInChildren<PlayerAvatarLeftArm>(true).leftArmTransform),
            (Bone.RightUpperArm, Bone.RightHand, visuals.playerAvatarRightArm.rightArmTransform),
        })
        {
            Transform end = shoulder.Find("Sona Hand") ?? new GameObject("Sona Hand").transform;
            end.SetParent(shoulder, false);
            end.localPosition = Vector3.forward * ArmLength;
            joints.Add((arm, shoulder, Matrix4x4.TRS(At(shoulder), hanging, Vector3.one)));
            joints.Add((hand, end, Matrix4x4.TRS(At(shoulder) + Vector3.down * ArmLength, hanging, Vector3.one)));
        }
        Tell(root, joints);
        return new Skeleton(root, joints);
    }

    /// <summary>Writes into the log how the parts of the first robot really stand, because no library tells how they rest.</summary>
    static void Tell(Transform root, List<(Bone, Transform, Matrix4x4)> joints)
    {
        if (told) return;
        told = true;
        string Part((Bone Bone, Transform Joint, Matrix4x4) one)
        {
            Renderer shape = one.Joint.GetComponentInChildren<Renderer>();
            string middle = shape == null ? "nothing" : one.Joint.InverseTransformPoint(shape.bounds.center).ToString("F2");
            return $"{one.Bone} ({one.Joint.name}) at {root.InverseTransformPoint(one.Joint.position):F2}, turned {(Quaternion.Inverse(root.rotation) * one.Joint.rotation).eulerAngles:F0}, shape at {middle}";
        }
        BepInEx.Logging.Logger.CreateLogSource("Sona").LogInfo("Robot: " + string.Join("; ", joints.Select(Part)));
    }
}

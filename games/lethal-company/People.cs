using System;
using GameNetcodeStuff;
using Sona.Unity;
using UnityEngine;
using UnityEngine.Rendering.HighDefinition;

namespace Sona.LethalCompany;

/// <summary>Knows who wears an avatar: every player, the arms that players see of themselves, the dead, and the masked who look like them.</summary>
static class People
{
    const float FullHealth = 100;
    /// <summary>Below this the game itself thinks that nobody speaks.</summary>
    const float Silence = 0.005f;

    /// <summary>The bodies that belong to one player or enemy.</summary>
    const int Body = 0, Arms = 1, Corpse = 2;

    static readonly Cast Cast = new();
    static string? name;

    /// <summary>Null until the game has shown a player.</summary>
    public static Paint? Paint { get; private set; }

    /// <summary>The player's whole body, of which they see the shadow.</summary>
    public static Character? Me { get; private set; }

    public static void Update(PlayerControllerB? me, float seconds)
    {
        Me = null;
        if (me == null || me.playerSteamId == 0) name = null;
        else name ??= me.playerSteamId.ToString();
        Engine.Online(name);
        if (me != null)
        {
            Paint ??= MakePaint();
            foreach (PlayerControllerB player in StartOfRound.Instance.allPlayerScripts)
            {
                if (player == me || (player.playerSteamId != 0 && (player.isPlayerControlled || player.isPlayerDead))) Update(player, player == me, seconds);
            }
            foreach (EnemyAI enemy in RoundManager.Instance.SpawnedEnemies)
            {
                if (enemy is MaskedPlayerEnemy { mimickingPlayer: { } lost } masked && lost != null && (lost == me || lost.playerSteamId != 0)) Update(masked, lost, lost == me, seconds);
            }
        }
        Cast.Sweep();
    }

    static void Update(PlayerControllerB player, bool isMe, float seconds)
    {
        int id = player.GetInstanceID();
        Character? body = Cast.Find(id, Body);
        if (body == null)
        {
            body = Cast.Add(id, Body, Enter(isMe, player, Bones(player)));
            body.Originals = new Renderer[] { player.thisPlayerModel, player.thisPlayerModelLOD1, player.thisPlayerModelLOD2, player.playerBadgeMesh.GetComponent<Renderer>(), player.playerBetaBadgeMesh };
            body.Carry(Bone.RightHand, player.serverItemHolder);
        }
        body.Follow(player.thisPlayerModel);
        body.Watch(player.health / FullHealth, !player.isPlayerDead);
        body.Speak(Loudness(player, isMe), Silence, seconds);
        if (isMe)
        {
            Me = body;
            body.Held = player.currentlyHeldObjectServer == null ? null : (player.currentlyHeldObjectServer.gameObject, player.localItemHolder, player.serverItemHolder);
        }
        body.Update(seconds);

        if (isMe)
        {
            Character? arms = Cast.Find(id, Arms);
            if (arms == null)
            {
                arms = Cast.Add(id, Arms, Character.Me(new Skeleton(Bones(player), player.playerModelArmsMetarig, player.thisPlayerModelArms, followJoints: true), Paint!));
                arms.View = View.Arms;
                arms.Originals = new Renderer[] { player.thisPlayerModelArms };
            }
            arms.Follow(player.thisPlayerModelArms);
            arms.Update(seconds);
        }
        if (player.deadBody != null) Update(player.deadBody, player, isMe, seconds);
    }

    static void Update(DeadBodyInfo dead, PlayerControllerB player, bool isMe, float seconds)
    {
        int id = dead.GetInstanceID();
        Character? corpse = Cast.Find(id, Corpse);
        if (corpse == null)
        {
            SkinnedMeshRenderer remains = dead.GetComponentInChildren<SkinnedMeshRenderer>();
            if (remains == null) return;
            corpse = Cast.Add(id, Corpse, Enter(isMe, player, new Skeleton(Bones(player), dead.transform, remains, loose: true)));
            corpse.Originals = new Renderer[] { remains };
            corpse.Follow(remains);
        }
        corpse.Visible = dead.gameObject.activeInHierarchy && !dead.deactivated;
        corpse.Update(seconds);
        corpse.Report(Trigger.Dead, true);
    }

    static void Update(MaskedPlayerEnemy masked, PlayerControllerB lost, bool isMe, float seconds)
    {
        int id = masked.GetInstanceID();
        Character? body = Cast.Find(id, Body);
        if (body == null)
        {
            body = Cast.Add(id, Body, Enter(isMe, lost, new Skeleton(masked.rendererLOD0.transform, new[] { masked.rendererLOD0 }, rename: Rename)));
            body.Originals = new Renderer[] { masked.rendererLOD0, masked.rendererLOD1, masked.rendererLOD2 };
        }
        body.Follow(masked.rendererLOD0);
        body.Update(seconds);
    }

    static Skeleton Bones(PlayerControllerB player) => new(player.thisPlayerModel.transform, new[] { player.thisPlayerModel }, rename: Rename);

    static Character Enter(bool isMe, PlayerControllerB player, Skeleton skeleton) =>
        isMe ? Character.Me(skeleton, Paint!) : Character.Player(player.playerSteamId.ToString(), skeleton, Paint!);

    static float Loudness(PlayerControllerB player, bool isMe)
    {
        Dissonance.DissonanceComms voices = StartOfRound.Instance.voiceChatModule;
        Dissonance.VoicePlayerState? voice = !isMe ? player.voicePlayerState : voices == null || voices.LocalPlayerName == null ? null : voices.FindPlayer(voices.LocalPlayerName);
        return voice is { IsSpeaking: true } && !player.isPlayerDead ? voice.Amplitude : 0;
    }

    /// <summary>The skeleton has Blender's names for a spine, and counts fingers from the thumb.</summary>
    static string Rename(Transform part)
    {
        string bone = part.name;
        switch (bone)
        {
            case "spine": return "hips";
            case "spine.001": return "spine";
            case "spine.002": return "chest";
            case "spine.003": return "upper chest";
            case "spine.004": return "head";
        }
        // The rest of a corpse hangs on a bone with the name of the whole object.
        if (bone.StartsWith("PlayerRagdoll", StringComparison.Ordinal)) return "hips";
        if (bone.StartsWith("finger", StringComparison.Ordinal) && bone.Length > 8 && bone[6] is >= '1' and <= '5')
        {
            string finger = new[] { "thumb", "index", "middle", "ring", "little" }[bone[6] - '1'];
            return $"{finger} {(bone.EndsWith(".001", StringComparison.Ordinal) ? 2 : 1)}.{bone[8]}";
        }
        // Such as "arm.L_upper".
        return bone.StartsWith("arm.", StringComparison.Ordinal) ? $"{bone.Substring(6)} arm.{bone[4]}" : bone;
    }

    static Paint MakePaint()
    {
        Material Lit(bool holes)
        {
            var material = new Material(Shader.Find("HDRP/Lit")) { hideFlags = HideFlags.DontUnloadUnusedAsset };
            material.SetFloat("_Smoothness", 0.1f);
            // The game's light is dim, and its cameras adapt to it. What glows must not follow them.
            material.SetFloat("_EmissiveExposureWeight", 0);
            HDMaterial.SetAlphaClipping(material, holes);
            HDMaterial.ValidateMaterial(material);
            return material;
        }

        return new Paint
        {
            Opaque = Lit(false),
            Cutout = Lit(true),
            Texture = "_BaseColorMap",
            Color = "_BaseColor",
            Cutoff = "_AlphaCutoff",
            Sides = "_CullMode",
            EmissionKeyword = "_EMISSIVE_COLOR_MAP",
            EmissionColor = "_EmissiveColor",
            EmissionTexture = "_EmissiveColorMap",
        };
    }
}

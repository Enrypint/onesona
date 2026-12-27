using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using RoR2;
using Sona.Unity;
using UnityEngine;
using Character = Sona.Unity.Character;

namespace Sona.RiskOfRain2;

/// <summary>One figure of a player, and the avatar that takes its place.</summary>
sealed class Survivor : IDisposable
{
    const float Height = 1.75f;
    /// <summary>The game makes whoever is this close to the camera see-through, which avatars cannot be.</summary>
    const float Faint = 0.3f;
    /// <summary>Items and costumes appear a moment after the game has counted them. In seconds.</summary>
    const float Patience = 1;

    /// <summary>These are machines, a plant and animals. The avatar walks by itself instead of copying them.</summary>
    static readonly HashSet<string> Beasts = new() { "ToolbotBody", "TreebotBody", "CrocoBody", "HereticBody", "ChefBody" };

    /// <summary>The names of parts that hands hold. The Railgunner, her backpack and the Captain's arm are none.</summary>
    static readonly Regex Weapon = new("gun(?!ner|arm|backpack)|pistol|rifle|smg|sword|(?<!el)bow|blade|knife|weapon", RegexOptions.IgnoreCase);

    /// <summary>The joints of those weapons that have a skin. It names all other joints of the survivor, too.</summary>
    static readonly HashSet<string> Grips = new() { "SwordBase", "BowRoot", "GunRoot", "weapon_hand_M", "L_Hand_Object", "R_Hand_Object" };

    /// <summary>Joints whose names the engine cannot guess, or guesses wrong.</summary>
    static readonly Dictionary<string, string> Joints = new()
    {
        ["stomach"] = "spine", ["Stomach"] = "spine", ["spine"] = "", ["spine2"] = "",
        // The Seeker and the False Son
        ["Spine1"] = "spine", ["Spine2"] = "chest", ["Spine3"] = "upper chest", ["L_Clav"] = "clavicle.l", ["R_Clav"] = "clavicle.r",
        // The Drifter
        ["scapula_l"] = "clavicle.l", ["scapula_r"] = "clavicle.r", ["shoulder_l"] = "upper arm.l", ["shoulder_r"] = "upper arm.r",
        ["hip_l"] = "thigh.l", ["hip_r"] = "thigh.r", ["wirst_l"] = "hand.l",
        // The Operator, whose right arm is a machine
        ["arm_robot_R_shldr"] = "upper arm.r", ["arm_robot_R_elbow"] = "lower arm.r", ["arm_robot_R_wrist"] = "hand.r",
        ["finger_pointer_L_01"] = "index1.l", ["finger_pointer_L_02"] = "index2.l", ["finger_pointer_L_03"] = "index3.l",
    };

    readonly CharacterModel model;
    readonly CharacterBody? body;
    readonly SkinnedMeshRenderer skin;
    readonly Paint paint;
    readonly bool isAlive, walks;
    /// <summary>What the game does not count as a part, but hangs on head or trunk from the start, such as the screens on a backpack.</summary>
    readonly Renderer[] fixtures;
    CharacterModel.RendererInfo[]? parts;
    (int Items, bool Shown) state;
    float nextLook;

    /// <summary>Null for the player on this computer.</summary>
    public readonly string? Player;

    public Character Wearer { get; private set; }

    /// <summary>What is left stays where it is, although the player has no body any more.</summary>
    public bool Fell { get; private set; }

    public bool IsMe => Player == null && !Fell;

    /// <summary>A figure has no parts until its costume is loaded.</summary>
    public static bool IsReady(CharacterModel model) => Skins(model).Length > 0;

    /// <summary>In the lobby there is a <paramref name="model"/> without a <paramref name="body"/>.</summary>
    public Survivor(CharacterModel model, CharacterBody? body, string kind, string? player, Paint paint)
    {
        (this.model, this.body, this.paint, Player, isAlive) = (model, body, paint, player, body != null);
        SkinnedMeshRenderer[] skins = Skins(model);
        skin = skins.Contains(model.mainSkinnedMeshRenderer) ? model.mainSkinnedMeshRenderer : skins[0];
        walks = Beasts.Contains(kind) || !Bones(false).IsHuman;
        Wearer = Enter();
        fixtures = model.GetComponentsInChildren<Renderer>(true).Where(part => part is MeshRenderer or SkinnedMeshRenderer && Wearer.Above(part.transform) <= Bone.Jaw).ToArray();
        if (player == null && body != null) body.onSkillActivatedAuthority += Attack;
        if (player == null && body != null) GlobalEventManager.onClientDamageNotified += Kill;
    }

    public void Update(float seconds)
    {
        HealthComponent? health = body == null ? null : body.healthComponent;
        bool fell = isAlive && (health == null || !health.alive);
        if (fell != Fell)
        {
            Fell = fell;
            // Somebody who falls leaves their root behind.
            Wearer.Dispose();
            Wearer = Enter();
            parts = null;
            if (fell) Wearer.Report(Trigger.Dying);
        }
        Dress();
        Wearer.Follow(skin);
        Wearer.Visible &= model.visibility != VisibilityLevel.Invisible && model.fade > Faint;
        // Whoever is cloaked shimmers, and their own team sees them a little better.
        Wearer.Disguise = model.visibility switch
        {
            VisibilityLevel.Cloaked => CharacterModel.cloakedMaterial,
            VisibilityLevel.Revealed => CharacterModel.revealedMaterial,
            _ => null,
        };
        if (health != null)
        {
            Wearer.Watch(health.fullCombinedHealth > 0 ? (health.health + health.shield) / health.fullCombinedHealth : 1, health.alive);
            Wearer.Report(Trigger.Burning, Burns(body!));
        }
        else if (Fell)
        {
            Wearer.Report(Trigger.Dead, true);
        }
        if (walks) Wearer.Walk(body != null && body.characterMotor != null && !body.characterMotor.isGrounded, seconds);
        Wearer.Update(seconds);
    }

    public void Dispose()
    {
        if (body != null) body.onSkillActivatedAuthority -= Attack;
        GlobalEventManager.onClientDamageNotified -= Kill;
        Wearer.Dispose();
    }

    Character Enter()
    {
        Skeleton skeleton = walks ? new Skeleton(model.transform, Height) : Bones(Fell);
        return Player == null ? Character.Me(skeleton, paint) : Character.Player(Player, skeleton, paint);
    }

    Skeleton Bones(bool loose) => new(model.transform, Skins(model), rename: Name, loose: loose, stray: true);

    static SkinnedMeshRenderer[] Skins(CharacterModel model) =>
        model.baseRendererInfos.Select(part => part.renderer).OfType<SkinnedMeshRenderer>().Where(skin => skin != null && skin.sharedMesh != null).ToArray();

    /// <summary>Hides the survivor and lets the avatar hold the weapons. Costumes and items change now and then.</summary>
    void Dress()
    {
        var now = (model.parentedPrefabDisplays.Count, People.ShowsItems);
        if (parts == model.baseRendererInfos && now == state && Time.unscaledTime < nextLook) return;
        (parts, state, nextLook) = (model.baseRendererInfos, now, Time.unscaledTime + Patience);

        var hidden = new List<Renderer>();
        foreach (Renderer part in parts.Select(part => part.renderer).Where(part => part != null))
        {
            if (walks || !Weapon.IsMatch(part.name)) hidden.Add(part);
            else if (part is not SkinnedMeshRenderer weapon) Wearer.Hold(part.transform);
            else foreach (Transform grip in weapon.bones.Where(joint => joint != null && Grips.Contains(joint.name))) Wearer.Hold(grip);
        }
        GameObject[] items = model.parentedPrefabDisplays.Select(display => display.instance).Where(item => item != null).ToArray();
        hidden.AddRange(fixtures.Where(part => part != null && !items.Any(item => part.transform.IsChildOf(item.transform))));
        foreach (GameObject item in items)
        {
            if (People.ShowsItems && !walks) Wearer.Carry(item.transform);
            else hidden.AddRange(item.GetComponentsInChildren<Renderer>(true));
        }
        Wearer.Originals = hidden.ToArray();
    }

    static bool Burns(CharacterBody body) => Has(body, RoR2Content.Buffs.OnFire) || Has(body, DLC1Content.Buffs.StrongerBurn);

    static bool Has(CharacterBody body, BuffDef? buff) => buff != null && body.HasBuff(buff);

    void Attack(GenericSkill skill)
    {
        // The third skill is there to get away.
        if (body != null && skill != body.skillLocator.utility) Wearer.Report(Trigger.Attacking);
    }

    void Kill(DamageDealtMessage hit)
    {
        if (body != null && hit.attacker == body.gameObject && hit.victim != null && hit.victim.TryGetComponent(out HealthComponent victim) && !victim.alive) Wearer.Report(Trigger.Killing);
    }

    /// <summary>What the engine should take a joint for. The survivors are the work of many years and hands.</summary>
    static string Name(Transform part)
    {
        string bone = part.name;
        if (Joints.TryGetValue(bone, out string known)) return known;
        // The Loader's machine has arms and hands, too.
        if (bone.StartsWith("mech.", StringComparison.Ordinal)) return "";
        // "finger1.2.l" is the second joint of the index finger. The engine counts joints from 0.
        Match finger = Regex.Match(bone, @"^finger(\d)[._](\d)[._]([lr])$");
        if (finger.Success) return $"finger{finger.Groups[1].Value}{finger.Groups[2].Value[0] - '1'}.{finger.Groups[3].Value}";
        finger = Regex.Match(bone, @"^finger_(middle|ring|pinkie|thumb)_(L)_0(\d)$");
        if (finger.Success) return $"{finger.Groups[1].Value.Replace("pinkie", "pinky")}{finger.Groups[3].Value}.{finger.Groups[2].Value}";
        // The Void Fiend has only one hand and does not say which.
        if (Regex.IsMatch(bone, @"^(Hand|(Index|Middle|Ring|Pinky|Thumb)\d)$")) return bone + ".l";
        // Such as "calfL".
        return Regex.IsMatch(bone, "^[a-z_]+[LR]$") ? $"{bone.Substring(0, bone.Length - 1)}.{bone[^1]}" : bone;
    }
}

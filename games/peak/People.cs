using System.Linq;
using Sona.Unity;
using UnityEngine;
using Scout = Character;
using Wearer = Sona.Unity.Character;

namespace Sona.Peak;

/// <summary>Knows who wears an avatar: every scout, and the hands that players see of themselves. The game moves the bodies with physics, and
/// hands hold on to rock and ropes, so the avatars' joints stay where the scouts' joints are.</summary>
static class People
{
    /// <summary>What belongs to one scout.</summary>
    const int Body = 0, Arms = 1;

    static readonly Cast Cast = new();
    static Paint? paint;

    public static Paint Paint => paint ??= Sona.Unity.Paint.Universal();

    /// <summary>The player's whole body, of which they see the shadow.</summary>
    public static Wearer? Me { get; private set; }

    /// <summary>The game hides the body of whoever looks out of its eyes.</summary>
    public static bool InFirstPerson(Scout scout) => scout.IsLocal && !scout.refs.hideTheBody.isShowing;

    public static void Update(float seconds)
    {
        Me = null;
        Scout me = Scout.localCharacter;
        Engine.Online(me == null ? null : Id(me));
        foreach (Scout scout in Scout.AllCharacters)
        {
            if (scout == null || scout.isBot || scout.isScoutmaster || scout.refs.mainRenderer == null || (scout != me && Id(scout) == null)) continue;
            Update(scout, seconds);
        }
        Cast.Sweep();
    }

    static void Update(Scout scout, float seconds)
    {
        int id = scout.GetInstanceID();
        SkinnedMeshRenderer skin = scout.refs.mainRenderer;
        Wearer? body = Cast.Find(id, Body);
        if (body == null)
        {
            // Clothes, hats and the game's own shadows belong to the scout and not to the avatar.
            body = Cast.Add(id, Body, Enter(scout));
            body.Originals = scout.refs.customization.refs.AllRenderers.Append(skin).ToArray();
        }
        body.Follow(skin);
        body.Watch(1 - Mathf.Clamp01(scout.refs.afflictions.statusSum), !scout.data.dead);
        body.Report(Trigger.Sleeping, scout.data.passedOut && !scout.data.dead);
        body.Speak(scout.refs.animatedMouth.isSpeaking ? scout.refs.animatedMouth.NormalizedAmplitude : 0, 0, seconds);
        if (scout.IsLocal)
        {
            Me = body;
            Wearer? arms = Cast.Find(id, Arms);
            if (arms == null)
            {
                arms = Cast.Add(id, Arms, Enter(scout));
                arms.View = View.Arms;
            }
            arms.LookOut(body, InFirstPerson(scout), seconds);
        }
        body.Update(seconds);
    }

    static Wearer Enter(Scout scout)
    {
        var skeleton = new Skeleton(scout.refs.mainRenderer, Name);
        return scout.IsLocal ? Wearer.Me(skeleton, Paint) : Wearer.Player(Id(scout)!, skeleton, Paint);
    }

    /// <summary>What the game's network calls a player on every computer.</summary>
    static string? Id(Scout scout)
    {
        string? id = scout.photonView == null || scout.photonView.Owner == null ? null : scout.photonView.Owner.UserId;
        return string.IsNullOrEmpty(id) ? null : id;
    }

    static string Name(Transform bone) => bone.TryGetComponent(out Bodypart part) ? Skeleton.NameOfPart(part.partType.ToString()) : bone.name;
}

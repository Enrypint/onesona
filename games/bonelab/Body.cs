using System;
using System.Linq;
using Sona.Unity;
using UnityEngine;

namespace Sona.Bonelab;

/// <summary>A human body of the game and the avatar in its place. The avatar's joints sit where the game's joints are, so its hands stay
/// on grips and controllers.</summary>
sealed class Body : IDisposable
{
    /// <summary>Fusion lets a voice fade out, so it never quite reaches 0.</summary>
    const float Silence = 0.02f;

    readonly Animator human;
    readonly Transform hips, anchor;
    readonly GameObject skin;
    readonly Character[] characters;

    Body(GameObject owner, Animator human, SkinnedMeshRenderer[] skins, Func<Skeleton, Character[]> enter)
    {
        this.human = human;
        // The game moves the bones and not the model's own root. The anchor starts at that root, where the skins tell how the bones rest,
        // and then goes along with the hips.
        anchor = new GameObject("Sona Anchor").transform;
        anchor.SetParent(human.transform, false);
        hips = human.GetBoneTransform(HumanBodyBones.Hips);
        skin = skins[0].gameObject;
        characters = enter(new Skeleton(anchor, skins, followJoints: true, humanoid: human));
        Character.Originals = owner.GetComponentsInChildren<Renderer>(true).ToArray();
    }

    /// <summary>The one to report events to.</summary>
    public Character Character => characters[0];

    /// <summary>Everything that <paramref name="owner"/> shows disappears while the avatar is worn. Null when the body is not human.</summary>
    public static Body? Of(GameObject owner, Animator human, Func<Skeleton, Character[]> enter)
    {
        SkinnedMeshRenderer[] skins = owner.GetComponentsInChildren<SkinnedMeshRenderer>(true).Where(skin => skin.sharedMesh != null).ToArray();
        return human != null && human.isHuman && skins.Length > 0 ? new Body(owner, human, skins, enter) : null;
    }

    /// <summary>Moves the mouth, also that of the shadow and the reflection.</summary>
    public void Speak(float loudness, float seconds)
    {
        foreach (Character character in characters) character.Speak(loudness, Silence, seconds);
    }

    public void Update(float seconds)
    {
        anchor.position = hips.position;
        foreach (Character character in characters)
        {
            character.Layer = skin.layer;
            character.Visible = human.gameObject.activeInHierarchy;
            character.Update(seconds);
        }
    }

    public void Dispose()
    {
        foreach (Character character in characters) character.Dispose();
        if (anchor != null) UnityEngine.Object.Destroy(anchor.gameObject);
    }
}

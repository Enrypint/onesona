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

    /// <summary>The body of the game.</summary>
    public readonly Animator Human;
    readonly GameObject skin;
    readonly Character[] characters;

    Body(GameObject owner, Animator human, SkinnedMeshRenderer[] skins, Func<Skeleton, Character[]> enter, Wounds wounds)
    {
        Human = human;
        skin = skins[0].gameObject;
        // The game moves the bones and not the model's own root.
        characters = enter(new Skeleton(human.transform, skins, followJoints: true, humanoid: human, loose: true, longHands: true));
        foreach (Character character in characters) character.Wounds = wounds;
        Character.Originals = owner.GetComponentsInChildren<Renderer>(true).ToArray();
    }

    /// <summary>The one to report events to.</summary>
    public Character Character => characters[0];

    /// <summary>The one that is whole: in first person the other has no head.</summary>
    public Character Whole => characters[^1];

    /// <summary>Everything that <paramref name="owner"/> shows disappears while the avatar is worn. Null when the body is not human.</summary>
    public static Body? Of(GameObject owner, Animator human, Func<Skeleton, Character[]> enter, Wounds wounds)
    {
        SkinnedMeshRenderer[] skins = owner.GetComponentsInChildren<SkinnedMeshRenderer>(true).Where(skin => skin.sharedMesh != null).ToArray();
        return human != null && human.isHuman && skins.Length > 0 ? new Body(owner, human, skins, enter, wounds) : null;
    }

    /// <summary>Moves the mouth, also that of the shadow and the reflection.</summary>
    public void Speak(float loudness, float seconds)
    {
        foreach (Character character in characters) character.Speak(loudness, Silence, seconds);
    }

    public void Update(float seconds)
    {
        foreach (Character character in characters)
        {
            character.Layer = skin.layer;
            character.Visible = Human.gameObject.activeInHierarchy;
            character.Update(seconds);
        }
    }

    public void Dispose()
    {
        foreach (Character character in characters) character.Dispose();
    }
}

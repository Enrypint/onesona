using System;
using System.Collections.Generic;
using UnityEngine;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>An avatar that stands on a stage for the menu.</summary>
public sealed class Preview : IDisposable
{
    readonly GameObject stand = Stage.Add("Preview");
    readonly Stage stage;
    readonly Paint paint;
    readonly List<MeshRenderer> shown = new();
    readonly int layer;
    string avatar = "";
    Character? character;
    bool held, dragging;
    float grip;

    /// <summary>In degrees; at 0 the avatar looks at the camera.</summary>
    public float Turn = 20;

    /// <summary><paramref name="layer"/> must be one that the game's own cameras do not draw at that place. The size is in pixels.</summary>
    public Preview(Paint paint, int layer, int width, int height)
    {
        this.paint = paint;
        this.layer = layer;
        stage = new Stage(layer, width, height);
        stand.transform.position = stage.Place;
    }

    /// <summary>Show this in the menu.</summary>
    public RenderTexture Picture => stage.Picture;

    /// <summary>Draws the avatar with this id. Call once per frame. It wears the player's toggles, or tries on <paramref name="toggles"/>, one bit each.</summary>
    public void Show(string avatar, float seconds, ulong? toggles = null)
    {
        if (this.avatar != avatar)
        {
            this.avatar = avatar;
            character?.Dispose();
            character = avatar == "" ? null : Character.Wearing(avatar, new Skeleton(stand.transform, 1.75f), paint);
            if (character != null) Stage.Brighten(character.Renderer);
        }
        stand.transform.rotation = Quaternion.Euler(0, Turn, 0);
        if (character != null)
        {
            character.Layer = layer;
            if (toggles is { } bits) character.TryOn(bits);
            character.Update(seconds);
        }

        shown.Clear();
        if (character is { Dressed: true }) shown.Add(character.Renderer);
        stage.Shoot(shown.Count == 0 ? 1.75f : Mathf.Max(character!.Top, 0.1f), shown);
    }

    /// <summary>Lets the mouse turn the avatar. A drag has to begin on the <paramref name="picture"/>, and its whole width is a full turn.</summary>
    public void Drag(RectTransform picture, Vector2 mouse, bool held)
    {
        Vector2 place = picture.InverseTransformPoint(mouse);
        if (!this.held) dragging = held && picture.rect.Contains(place);
        else if (held && dragging) Turn -= (place.x - grip) * 360 / picture.rect.width;
        (this.held, grip) = (held, place.x);
    }

    public void Dispose()
    {
        character?.Dispose();
        stage.Dispose();
        Object.Destroy(stand);
    }
}

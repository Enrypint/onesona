using System;
using System.Collections.Generic;
using UnityEngine;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>An avatar that stands on a stage for the menu.</summary>
public sealed class Preview : IDisposable
{
    const float ZoomStep = 1.15f, Closest = 5;

    readonly GameObject stand = Stage.Add("Preview");
    readonly Stage stage;
    readonly Paint paint;
    readonly List<MeshRenderer> shown = new();
    readonly int layer;
    string avatar = "";
    Character? character;
    bool held, dragging;
    Vector2 grip;
    float zoom = 1, middle = 0.5f;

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

    /// <summary>Draws the avatar with this id. Call once per frame. It wears the player's toggles, or <paramref name="triesOn"/> what the
    /// player points at on the wheel.</summary>
    public void Show(string avatar, float seconds, bool triesOn = false)
    {
        if (this.avatar != avatar)
        {
            this.avatar = avatar;
            character?.Dispose();
            character = avatar == "" ? null : Character.Wearing(avatar, new Skeleton(stand.transform, 1.75f), paint);
            foreach (MeshRenderer renderer in character?.Renderers ?? new MeshRenderer[0]) Stage.Brighten(renderer);
        }
        stand.transform.rotation = Quaternion.Euler(0, Turn, 0);
        if (character != null)
        {
            character.Layer = layer;
            if (triesOn) character.TryOn();
            character.Update(seconds);
        }

        shown.Clear();
        if (character is { Dressed: true }) shown.AddRange(character.Renderers);
        stage.Shoot(shown.Count == 0 ? 1.75f : Mathf.Max(character!.Top, 0.1f), shown, zoom, middle);
    }

    /// <summary>Lets the mouse turn the avatar, and its wheel come closer to what is under it. A drag has to begin on the
    /// <paramref name="picture"/>, and its whole width is a full turn.</summary>
    public void Drag(RectTransform picture, Vector2 mouse, bool held, float scroll)
    {
        Vector2 place = picture.InverseTransformPoint(mouse);
        bool above = picture.rect.Contains(place);
        float height = Stage.Seen / picture.rect.height, before = zoom;
        if (above && scroll != 0) zoom = Mathf.Clamp(zoom * (scroll > 0 ? ZoomStep : 1 / ZoomStep), 1, Closest);
        middle += (place.y - picture.rect.center.y) * height * (1 / before - 1 / zoom);
        if (!this.held) dragging = held && above;
        else if (held && dragging)
        {
            Turn -= (place.x - grip.x) * 360 / picture.rect.width;
            middle -= (place.y - grip.y) * height / zoom;
        }
        float room = Stage.Seen * (1 - 1 / zoom) / 2;
        middle = Mathf.Clamp(middle, 0.5f - room, 0.5f + room);
        (this.held, grip) = (held, place);
    }

    public void Dispose()
    {
        character?.Dispose();
        stage.Dispose();
        Object.Destroy(stand);
    }
}

using System;
using UnityEngine;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>A small stage below the world where an avatar stands for the menu.</summary>
public sealed class Preview : IDisposable
{
    static readonly Vector3 Stage = Vector3.down * 1000;

    readonly GameObject stand = new("Sona Preview");
    readonly Camera camera;
    readonly Light light;
    readonly Paint paint;
    readonly int layer;
    string avatar = "";
    Character? character;
    bool held, dragging;
    float grip;

    /// <summary>Show this in the menu.</summary>
    public readonly RenderTexture Picture;
    /// <summary>In degrees; at 0 the avatar looks at the camera.</summary>
    public float Turn = 20;

    /// <summary><paramref name="layer"/> must be one that the game's own cameras do not draw at that place. The size is in pixels.</summary>
    public Preview(Paint paint, int layer, int width, int height)
    {
        this.paint = paint;
        this.layer = layer;
        Object.DontDestroyOnLoad(stand);
        stand.transform.position = Stage;
        Picture = new RenderTexture(width, height, 24) { hideFlags = HideFlags.DontUnloadUnusedAsset, antiAliasing = 4 };

        camera = Child("Camera").AddComponent<Camera>();
        camera.enabled = false;
        camera.targetTexture = Picture;
        camera.cullingMask = 1 << layer;
        camera.clearFlags = CameraClearFlags.SolidColor;
        camera.backgroundColor = Color.clear;
        camera.fieldOfView = 25;
        camera.nearClipPlane = 0.1f;
        camera.farClipPlane = 20;

        light = Child("Light").AddComponent<Light>();
        light.enabled = false;
        light.type = LightType.Directional;
        light.cullingMask = 1 << layer;
        light.transform.rotation = Quaternion.Euler(25, 165, 0);
    }

    /// <summary>Draws the avatar with this id. Call once per frame. It wears the player's toggles, or tries on <paramref name="toggles"/>, one bit each.</summary>
    public void Show(string avatar, float seconds, ulong? toggles = null)
    {
        if (this.avatar != avatar)
        {
            this.avatar = avatar;
            character?.Dispose();
            character = avatar == "" ? null : Character.Wearing(avatar, new Skeleton(stand.transform, 1.75f), paint);
        }
        stand.transform.rotation = Quaternion.Euler(0, Turn, 0);
        if (character != null)
        {
            character.Layer = layer;
            if (toggles is { } bits) character.TryOn(bits);
            character.Update(seconds);
        }

        // The camera steps back until the avatar fits, whether it is a child or a giant.
        float height = character == null ? 1.75f : Mathf.Max(character.Top, 0.1f);
        camera.transform.position = Stage + new Vector3(0, height * 0.5f, height * 2.6f);
        camera.transform.rotation = Quaternion.Euler(0, 180, 0);
        light.enabled = true;
        camera.Render();
        light.enabled = false;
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
        Object.Destroy(camera.gameObject);
        Object.Destroy(light.gameObject);
        Object.Destroy(stand);
        Object.Destroy(Picture);
    }

    /// <summary>Not a child of the stand, which turns.</summary>
    GameObject Child(string name)
    {
        var child = new GameObject($"Sona {name}");
        Object.DontDestroyOnLoad(child);
        return child;
    }
}

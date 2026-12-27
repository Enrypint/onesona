using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>The player's avatar in a corner of the screen, doing what the player does. The avatar in the world is computed anyway, so this
/// only draws it and what its hands hold once more, on a stage.</summary>
public sealed class Doll
{
    /// <summary>In units of a <see cref="Look.Layer"/>.</summary>
    const float Margin = 16;
    const float WidthPerHeight = 0.8f, Turn = 20, Follow = 3;
    /// <summary>Below everything that the game draws itself.</summary>
    const int Order = -100;
    static readonly string?[] Corners = { null, "topLeft", "topRight", "bottomLeft", "bottomRight" };
    static readonly int[] Sizes = { 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80 };

    /// <summary>What a player gets who has chosen nothing yet. A game without a doll leaves it null.</summary>
    public static (bool On, string Corner)? AtFirst;

    readonly int stageLayer;
    readonly List<MeshRenderer> copies = new();
    readonly List<(MeshRenderer, Matrix4x4)> originals = new();
    readonly List<(MeshRenderer, int)> copied = new();
    Stage? stage;
    RectTransform? layer;
    (string?, int, int, int) shown;
    Vector3 drift;
    State? read;
    string? chosen;
    int size;

    /// <summary><paramref name="stageLayer"/> is for <see cref="Stage"/>.</summary>
    public Doll(int stageLayer)
    {
        this.stageLayer = stageLayer;
        Engine.Stopped += Remove;
    }

    /// <summary>Null when there is none.</summary>
    static string? Corner => AtFirst is { } first && Engine.State.Option("doll", first.On) ? Engine.State.Option("dollCorner", first.Corner) : null;
    /// <summary>In percent of the screen's height.</summary>
    static int Size => Mathf.Clamp(Engine.State.Option("dollSize", 25), Sizes[0], Sizes[^1]);

    internal static IEnumerable<Menu.Row> Settings
    {
        get
        {
            if (AtFirst == null) yield break;
            yield return new Menu.Row(Texts.Get("doll"), Texts.Get(Corner == null ? "off" : "doll." + Corner), by =>
            {
                string? next = Menu.Next(Corners, Corner, by);
                Engine.SetOption("doll", next != null);
                if (next != null) Engine.SetOption("dollCorner", next);
            });
            yield return new Menu.Row(Texts.Get("doll.size"), $"{Size}%", by => Engine.SetOption("dollSize", Menu.Next(Sizes, Size, by)));
        }
    }

    /// <summary>Call every frame after the <paramref name="player"/>, whose view has to be full. Without a player there is no doll.</summary>
    public void Update(Character? player, float seconds)
    {
        if (read != Engine.State) (read, chosen, size) = (Engine.State, Corner, Size);
        string? corner = player is { Dressed: true, Visible: true, Gone: false } ? chosen : null;
        var now = (corner, size, Screen.width, Screen.height);
        if (shown != now)
        {
            Remove();
            if (corner != null) Build(corner);
            shown = now;
        }
        if (corner == null) return;

        // Who lies on the ground or falls off a roof leaves the place where they stood. The doll stays in the picture.
        Vector3 hips = player!.Place.inverse.MultiplyPoint3x4(player.Find(Bone.Hips)!.Value.GetColumn(3));
        drift = Vector3.Lerp(drift, new Vector3(hips.x, Mathf.Min(hips.y, 0), hips.z), seconds * Follow);
        Matrix4x4 toStage = Matrix4x4.TRS(stage!.Place, Quaternion.Euler(0, Turn, 0), Vector3.one) * Matrix4x4.Translate(-drift) * player.Place.inverse;

        player.Collect(originals);
        for (int i = 0; i < originals.Count; i++)
        {
            (MeshRenderer original, Matrix4x4 there) = originals[i];
            if (i == copies.Count) copies.Add(Copy());
            MeshRenderer copy = copies[i];
            copy.GetComponent<MeshFilter>().sharedMesh = original.GetComponent<MeshFilter>().sharedMesh;
            // Only the avatar changes its materials, with its toggles. What the hands hold is another thing when it looks different.
            if (i >= copied.Count || copied[i] != (original, player.Outfit)) copy.sharedMaterials = original.sharedMaterials;
            Matrix4x4 place = toStage * there;
            copy.transform.SetPositionAndRotation(place.GetColumn(3), place.rotation);
            copy.transform.localScale = place.lossyScale;
        }
        copied.Clear();
        foreach ((MeshRenderer original, _) in originals) copied.Add((original, player.Outfit));
        for (int i = 0; i < copies.Count; i++) copies[i].enabled = i < originals.Count;
        stage.Shoot(player.Top, copies);
    }

    void Build(string corner)
    {
        float height = Look.Height * size / 100, width = height * WidthPerHeight;
        stage = new Stage(stageLayer, Look.Pixels(width), Look.Pixels(height), aside: 100);
        layer = Look.Layer("Sona Doll", Order);
        float x = corner.EndsWith("Left") ? Margin : Look.Width - Margin - width, y = corner.StartsWith("top") ? Margin : Look.Height - Margin - height;
        var picture = Look.Box(layer, x, y, width, height).gameObject.AddComponent<RawImage>();
        picture.texture = stage.Picture;
        picture.raycastTarget = false;
    }

    void Remove()
    {
        if (stage == null) return;
        stage.Dispose();
        stage = null;
        Object.Destroy(layer!.gameObject);
        foreach (MeshRenderer copy in copies) Object.Destroy(copy.gameObject);
        copies.Clear();
        copied.Clear();
    }

    MeshRenderer Copy()
    {
        GameObject thing = Stage.Add("Doll");
        thing.layer = stageLayer;
        thing.AddComponent<MeshFilter>();
        var copy = thing.AddComponent<MeshRenderer>();
        Stage.Brighten(copy);
        copy.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off;
        return copy;
    }
}

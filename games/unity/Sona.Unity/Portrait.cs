#if NETSTANDARD
using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>The light and the lines of a picture that an avatar is put into.</summary>
public sealed class Style
{
    /// <summary>The lines are as wide as so many pixels of the picture.</summary>
    internal readonly float Edge, Depth;
    /// <summary>How much larger the avatar is drawn than it will be.</summary>
    internal readonly int Times;
    internal readonly bool Hard;
    internal readonly Vector4 Ink;
    internal readonly (string Name, Vector4 Value)[] Light;
    internal readonly float Steps;

    /// <summary>Reads what <c>poses.json</c> of a game says.</summary>
    internal Style(Dictionary<string, object?> json)
    {
        (Edge, Depth, Times, Steps, Hard) = (Number(json["edge"]), Number(json["depth"]), (int)Number(json["times"]), Number(json["steps"]), (bool)json["hard"]!);
        Ink = Vector(json["ink"]);
        Dictionary<string, object?>[] lamps = State.Objects(json["lamps"]).ToArray();
        Light = lamps.SelectMany((lamp, i) => new[] { ($"_Lamp{i + 1}", Vector(lamp["from"])), ($"_Light{i + 1}", Vector(lamp["color"])) }).Append(("_Sky", Vector(json["sky"]))).ToArray();
    }

    internal static float Number(object? json) => (float)(double)json!;

    internal static Vector4 Vector(object? json)
    {
        float[] parts = ((List<object?>)json!).Select(Number).ToArray();
        return new Vector4(parts[0], parts[1], parts.Length > 2 ? parts[2] : 0, parts.Length > 3 ? parts[3] : 0);
    }
}

/// <summary>How an avatar sits or stands in one picture of a game, and where.</summary>
public sealed class Setting
{
    internal readonly string Pose;
    internal readonly Style Style;
    /// <summary>In degrees. At 0 the avatar goes to the right, and at 90 it comes closer.</summary>
    internal readonly float Heading;
    /// <summary>In degrees, how far the camera looks down.</summary>
    internal readonly float Camera;
    /// <summary>In pixels of the picture, from the ground or the hips to the top of the avatar.</summary>
    internal readonly float Height;
    internal readonly bool OnHips;
    /// <summary>Where the ground below the hips, or the hips, are in the picture, from its upper left corner.</summary>
    internal readonly Vector2 Place;
    /// <summary>A part of the original picture that is not the character, from the upper left corner.</summary>
    public readonly Rect? Cargo;

    Setting(Dictionary<string, object?> json, Dictionary<string, Style> styles)
    {
        Pose = Json.Write(json);
        Style = styles[(string)json["style"]!];
        (Heading, Camera, Height) = (Style.Number(json["heading"]), Style.Number(json["camera"]), Style.Number(json["height"]));
        OnHips = json.TryGetValue("on", out object? on) && (string)on! == "hips";
        Place = Style.Vector(json["at"]);
        if (json.TryGetValue("cargo", out object? cargo) && Style.Vector(cargo) is var part) Cargo = new Rect(part.x, part.y, part.z, part.w);
    }

    /// <summary>All settings of a game by their names.</summary>
    public static Dictionary<string, Setting> Read(string json)
    {
        Dictionary<string, object?> all = Json.Parse(json);
        var styles = ((Dictionary<string, object?>)all["styles"]!).ToDictionary(style => style.Key, style => new Style((Dictionary<string, object?>)style.Value!));
        return ((Dictionary<string, object?>)all["pictures"]!).ToDictionary(picture => picture.Key, picture => new Setting((Dictionary<string, object?>)picture.Value!, styles));
    }
}

/// <summary>The player's avatar as a part of a picture that the game shows, such as a loading screen. It breathes, blinks and swings its tail.
/// The engine finds out how the avatar gets into the pose.</summary>
public sealed unsafe class Portrait : IDisposable
{
    /// <summary>Above a face or below a tail, in metres. Ears and tails swing.</summary>
    const float Room = 0.12f;
    const float Step = 1 / 60f;
    /// <summary>After so many steps everything hangs still.</summary>
    const int Settling = 60;
    const int Largest = 4096;
    /// <summary>A chin is about this much of the way from the ground to the top of a head. Long ears count only half.</summary>
    const float Brow = 1.12f;
    static readonly string[] Textures = { "_MainTex", "_GlowTex" }, Colors = { "_Color", "_GlowColor" };
    static readonly Matrix4x4 Missing = new(Vector4.one * float.NaN, Vector4.one * float.NaN, Vector4.one * float.NaN, Vector4.one * float.NaN);

    readonly Setting setting;
    readonly Paint paint;
    readonly uint id;
    readonly CommandBuffer orders = new() { name = "Sona" };
    readonly Material shrink = new(Cutout.Flat) { hideFlags = HideFlags.DontUnloadUnusedAsset };
    readonly Mesh mesh = new() { hideFlags = HideFlags.DontUnloadUnusedAsset };
    readonly List<int> shown = new();
    Material[] materials = new Material[0];
    Wardrobe? wardrobe;
    RenderTexture? large, small;
    ulong model;
    uint look;
    /// <summary>What the picture shows of the avatar, seen from the camera, in metres. Z goes away from it.</summary>
    Vector3 least, most;
    float scale;

    public Portrait(Setting setting, Paint paint)
    {
        (this.setting, this.paint) = (setting, paint);
        float* axes = stackalloc float[9] { -1, 0, 0, 0, 1, 0, 0, 0, 1 };
        Matrix4x4* rest = stackalloc Matrix4x4[Native.Bones];
        for (int i = 0; i < Native.Bones; i++) rest[i] = Missing;
        rest[(int)Bone.Hips] = Matrix4x4.Translate(Vector3.up);
        id = Native.sona_add(Native.sona_rig(axes, 1, false, rest), 0, null);
        if (!Native.sona_strike(id, setting.Pose)) throw new InvalidOperationException("The engine does not understand a pose");
        shrink.SetFloat("_Times", setting.Style.Times);
        shrink.SetFloat("_Soft", setting.Style.Hard ? 0 : 1);
        shrink.SetFloat("_Edge", setting.Style.Edge * setting.Style.Times);
    }

    /// <summary>Null until there is an avatar.</summary>
    public Texture? Picture => small;

    /// <summary>Where <see cref="Picture"/> belongs in the picture of the game, in its pixels and from its upper left corner.</summary>
    public Rect Place { get; private set; }

    /// <summary>Draws the avatar, whose lines are as light as <paramref name="glow"/> says, for example under the mouse.</summary>
    public void Draw(float glow, float seconds)
    {
        Matrix4x4 stand = Matrix4x4.identity;
        Native.Frame* frame = Native.sona_pose(id, null, &stand, seconds);
        if (frame == null)
        {
            Clear();
            return;
        }
        if (model != frame->Model || look != frame->Look || small == null)
        {
            Load(frame);
            for (int i = 0; i < Settling; i++) frame = Native.sona_pose(id, null, &stand, Step);
            Measure(frame);
        }
        mesh.InternalSetVertexBufferData(0, frame->Vertices, 0, 0, frame->VertexCount, sizeof(Native.Vertex), AvatarMesh.AsIs);

        orders.Clear();
        orders.SetRenderTarget(large);
        orders.ClearRenderTarget(true, true, Color.clear);
        // Shaders look against Z.
        orders.SetViewProjectionMatrices(Matrix4x4.Scale(new Vector3(1, 1, -1)) * View(), Matrix4x4.Ortho(least.x, most.x, least.y, most.y, least.z, most.z));
        for (int i = 0; i < shown.Count; i++) orders.DrawMesh(mesh, Matrix4x4.identity, materials[shown[i]], i, 2);
        shrink.SetVector("_Ink", Vector4.Lerp(setting.Style.Ink, Vector4.one, glow));
        orders.Blit(large, small, shrink, 3);
        Graphics.ExecuteCommandBuffer(orders);
    }

    public void Dispose()
    {
        Native.sona_remove(id);
        Clear();
        Undress();
        Object.Destroy(mesh);
        Object.Destroy(shrink);
        orders.Release();
    }

    /// <summary>From the avatar to the camera, whose X goes to the right, Y up and Z away.</summary>
    Matrix4x4 View()
    {
        Matrix4x4 hips;
        Vector3 middle = Native.sona_bone(id, Bone.Hips, &hips) ? (Vector3)hips.GetColumn(3) : Vector3.up;
        if (!setting.OnHips) middle.y = 0;
        // Somebody who looks along Z goes to the right for a camera that looks from their right side.
        Quaternion turn = Quaternion.Euler(-setting.Camera, 0, 0) * Quaternion.Euler(0, 90 + setting.Heading, 0);
        return Matrix4x4.Rotate(turn) * Matrix4x4.Translate(-middle);
    }

    void Undress()
    {
        foreach (Material material in materials) Object.Destroy(material);
        materials = new Material[0];
        wardrobe?.Release();
        wardrobe = null;
    }

    void Load(Native.Frame* frame)
    {
        Native.Model* source = Native.sona_model(id);
        if (model != frame->Model || wardrobe == null)
        {
            Wardrobe next = Wardrobe.Of(frame->Model, source, paint);
            Undress();
            wardrobe = next;
            materials = next.Materials.Select(Copy).ToArray();
            AvatarMesh.Resize(mesh, frame->VertexCount, 0);
            var indices = new int[source->IndexCount];
            for (int i = 0; i < indices.Length; i++) indices[i] = source->Indices[i];
            mesh.SetIndexBufferParams(indices.Length, IndexFormat.UInt32);
            mesh.SetIndexBufferData(indices, 0, 0, indices.Length, AvatarMesh.AsIs);
        }
        (model, look) = (frame->Model, frame->Look);
        var runs = new List<SubMeshDescriptor>();
        shown.Clear();
        for (int i = 0; i < frame->DrawCount; i++)
        {
            Native.Draw draw = frame->Draws[i];
            if ((draw.Views & Unity.View.Full) == 0) continue;
            runs.Add(new SubMeshDescriptor(draw.FirstIndex, draw.IndexCount) { bounds = AvatarMesh.Reach, vertexCount = frame->VertexCount });
            shown.Add(draw.Material);
        }
        mesh.SetSubMeshes(runs, AvatarMesh.AsIs);
        mesh.bounds = AvatarMesh.Reach;
    }

    Material Copy(Material original)
    {
        Material own = Figure.Own(original);
        var copy = new Material(Cutout.Flat) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        foreach (string name in Textures) copy.SetTexture(name, own.GetTexture(name));
        foreach (string name in Colors) copy.SetColor(name, own.GetColor(name));
        copy.SetFloat("_Cutoff", own.GetFloat("_Cutoff"));
        copy.SetFloat("_Steps", setting.Style.Steps);
        foreach ((string name, Vector4 value) in setting.Style.Light) copy.SetVector(name, value);
        return copy;
    }

    /// <summary>Finds out how large the avatar is in this pose, and makes the picture that fits.</summary>
    void Measure(Native.Frame* frame)
    {
        Native.Model* source = Native.sona_model(id);
        var vertices = (Native.Vertex*)frame->Vertices;
        Matrix4x4 view = View();
        (least, most) = (Vector3.one * float.MaxValue, Vector3.one * float.MinValue);
        byte[] tail = Share(frame, 1ul << 63), face = Share(frame, 1ul << (int)Bone.Head);
        var heights = new List<float>();
        float top = 0;
        for (int i = 0; i < frame->DrawCount; i++)
        {
            Native.Draw draw = frame->Draws[i];
            if ((draw.Views & Unity.View.Full) == 0) continue;
            for (int k = draw.FirstIndex; k < draw.FirstIndex + draw.IndexCount; k++)
            {
                int vertex = source->Indices[k];
                Vector3 place = view.MultiplyPoint3x4(vertices[vertex].Place);
                (least, most) = (Vector3.Min(least, place), Vector3.Max(most, place));
                if (tail[vertex] < 128) top = Mathf.Max(top, place.y);
                if (face[vertex] > 200) heights.Add(place.y);
            }
        }
        heights.Sort();
        float brow = heights.Count > 0 ? heights[(int)(heights.Count * 0.6f)] * Brow : top;
        float tall = Mathf.Max((brow + top) / 2, 0.01f);
        scale = setting.Height / tall;

        Vector3 room = Vector3.one * Room * tall;
        (least, most) = (least - room, most + room);
        int times = setting.Style.Times;
        // Whole pixels, so that the avatar's lie on those of the picture around it.
        Vector2 corner = setting.Place + new Vector2(least.x, -most.y) * scale;
        var from = new Vector2(Mathf.Floor(corner.x), Mathf.Floor(corner.y));
        int width = Mathf.Clamp(Mathf.CeilToInt((most.x - least.x) * scale) + 1, 1, Largest / times), height = Mathf.Clamp(Mathf.CeilToInt((most.y - least.y) * scale) + 1, 1, Largest / times);
        Place = new Rect(from.x, from.y, width, height);
        least.x = (from.x - setting.Place.x) / scale;
        most.y = (setting.Place.y - from.y) / scale;
        (most.x, least.y) = (least.x + width / scale, most.y - height / scale);
        shrink.SetFloat("_Step", setting.Style.Depth * tall / (most.z - least.z) * 0.9f);

        Clear();
        large = new RenderTexture(width * times, height * times, 24) { hideFlags = HideFlags.DontUnloadUnusedAsset, filterMode = FilterMode.Point };
        small = new RenderTexture(width, height, 0) { hideFlags = HideFlags.DontUnloadUnusedAsset, filterMode = setting.Style.Hard ? FilterMode.Point : FilterMode.Bilinear };
    }

    byte[] Share(Native.Frame* frame, ulong bones)
    {
        var shares = new byte[frame->VertexCount];
        fixed (byte* start = shares) Native.sona_shares(id, bones, start, (IntPtr)shares.Length);
        return shares;
    }

    void Clear()
    {
        Object.Destroy(large);
        Object.Destroy(small);
        (large, small) = (null, null);
    }
}
#endif

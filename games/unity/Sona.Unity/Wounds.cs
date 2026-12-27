using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>The blood of somebody who was hit. Every character that shows the same person has the same one, such as a body, its shadow and
/// its reflection. A wound is a small piece of the avatar's own surface with blood on it, so it moves and bends with the skin.</summary>
public sealed unsafe class Wounds
{
    /// <summary>The oldest one goes when there are more.</summary>
    const int Most = 16;
    const int MostTriangles = 1500;
    /// <summary>A cut is this much longer and thinner than a hole.</summary>
    const float Length = 1.8f, Thinness = 0.45f;

    internal sealed class Wound
    {
        /// <summary>The numbers of the avatar's vertices that lie in the wound, and where each is on the picture of the blood.</summary>
        public readonly List<int> Vertices = new();
        public readonly List<Vector2> Places = new();
        /// <summary>Three corners each, and which of the avatar's triangles it is.</summary>
        public readonly List<(int A, int B, int C, int From)> Triangles = new();
    }

    internal readonly List<Wound> All = new();
    ulong model;

    /// <summary>Changes when there are other wounds.</summary>
    internal int Changes { get; private set; }

    public void Clear()
    {
        if (All.Count == 0) return;
        All.Clear();
        Changes++;
    }

    /// <summary>Another avatar has not been hit.</summary>
    internal void Follow(ulong model)
    {
        if (this.model != model) Clear();
        this.model = model;
    }

    /// <summary>Everything is measured in the space of the avatar. The game's bodies are thicker or thinner than avatars, so the wound goes to
    /// the skin that is nearest to the line of the hit and looks towards it.</summary>
    internal void Add(Native.Frame* frame, int* indices, Vector3 place, Vector3 direction, float radius, bool cut)
    {
        var vertices = (Native.Vertex*)frame->Vertices;
        int nearest = -1;
        float least = float.MaxValue;
        for (int i = 0; i < frame->DrawCount; i++)
        {
            Native.Draw draw = frame->Draws[i];
            if ((draw.Views & View.Full) == 0) continue;
            for (int k = draw.FirstIndex; k < draw.FirstIndex + draw.IndexCount; k += 3)
            {
                Native.Vertex vertex = vertices[indices[k]];
                if (Vector3.Dot(vertex.Normal, direction) > 0) continue;
                Vector3 way = vertex.Place - place;
                float along = Vector3.Dot(way, direction), distance = way.sqrMagnitude - along * along * 0.9f;
                if (distance < least) (least, nearest) = (distance, indices[k]);
            }
        }
        if (nearest < 0) return;

        Native.Vertex middle = vertices[nearest];
        Quaternion turn = Quaternion.LookRotation(middle.Normal) * Quaternion.Euler(0, 0, UnityEngine.Random.Range(0f, 360f));
        Vector3 right = turn * Vector3.right / (radius * (cut ? Length : 1)), up = turn * Vector3.up / (radius * (cut ? Thinness : 1));
        var wound = new Wound();
        var known = new Dictionary<int, int>();
        // 1 is the edge of the picture.
        Vector2 Find(int vertex)
        {
            Vector3 way = vertices[vertex].Place - middle.Place;
            return new Vector2(Vector3.Dot(way, right), Vector3.Dot(way, up));
        }
        int Take(int vertex)
        {
            if (known.TryGetValue(vertex, out int number)) return number;
            wound.Vertices.Add(vertex);
            wound.Places.Add((Find(vertex) + Vector2.one) / 2);
            return known[vertex] = known.Count;
        }

        for (int i = 0; i < frame->DrawCount; i++)
        {
            Native.Draw draw = frame->Draws[i];
            if ((draw.Views & View.Full) == 0) continue;
            for (int k = draw.FirstIndex; k < draw.FirstIndex + draw.IndexCount && wound.Triangles.Count < MostTriangles; k += 3)
            {
                Native.Vertex corner = vertices[indices[k]];
                if (Mathf.Abs(Vector3.Dot(corner.Place - middle.Place, middle.Normal)) > radius || Vector3.Dot(corner.Normal, middle.Normal) < 0) continue;
                Vector2 a = Find(indices[k]), b = Find(indices[k + 1]), c = Find(indices[k + 2]);
                Vector2 low = Vector2.Min(a, Vector2.Min(b, c)), high = Vector2.Max(a, Vector2.Max(b, c));
                if (low.x > 1 || low.y > 1 || high.x < -1 || high.y < -1) continue;
                // Unity shows triangles whose corners run clockwise, the engine's run the other way.
                wound.Triangles.Add((Take(indices[k]), Take(indices[k + 2]), Take(indices[k + 1]), k));
            }
        }
        if (All.Count == Most) All.RemoveAt(0);
        All.Add(wound);
        Changes++;
    }
}

/// <summary>Draws the wounds of one character just above its skin.</summary>
sealed unsafe class Blood : IDisposable
{
    /// <summary>In metres.</summary>
    const float Above = 0.002f;
    const int Pixels = 128;

    static readonly Dictionary<Paint, Material> Materials = new();

    readonly GameObject body = new("Sona Blood");
    readonly Mesh mesh = new() { hideFlags = HideFlags.DontUnloadUnusedAsset };
    Native.Vertex[] vertices = new Native.Vertex[0];
    (Wounds?, int, uint, View) drawn;

    public Blood(Paint paint)
    {
        Object.DontDestroyOnLoad(body);
        mesh.MarkDynamic();
        body.AddComponent<MeshFilter>().sharedMesh = mesh;
        Renderer = body.AddComponent<MeshRenderer>();
        Renderer.sharedMaterial = Of(paint);
    }

    public MeshRenderer Renderer { get; }

    /// <summary>Only what <paramref name="view"/> shows of the avatar bleeds. An avatar that is only a shadow keeps its blood for the
    /// <see cref="Doll"/>.</summary>
    public void Draw(Wounds wounds, Native.Frame* frame, View view, int layer, ShadowCastingMode shadows, Matrix4x4 place)
    {
        if (drawn != (wounds, wounds.Changes, frame->Look, view)) Choose(wounds, frame, view);
        drawn = (wounds, wounds.Changes, frame->Look, view);
        Renderer.enabled = vertices.Length > 0;
        if (vertices.Length == 0) return;

        var skin = (Native.Vertex*)frame->Vertices;
        float above = Above / Mathf.Abs(place.lossyScale.x);
        int at = 0;
        foreach (Wounds.Wound wound in wounds.All)
        {
            foreach (int vertex in wound.Vertices)
            {
                vertices[at].Place = skin[vertex].Place + skin[vertex].Normal * above;
                vertices[at++].Normal = skin[vertex].Normal;
            }
        }
        fixed (Native.Vertex* first = vertices) mesh.InternalSetVertexBufferData(0, (IntPtr)first, 0, 0, vertices.Length, sizeof(Native.Vertex), AvatarMesh.AsIs);
        AvatarMesh.Put(body.transform, place);
        body.layer = layer;
        Renderer.shadowCastingMode = shadows == ShadowCastingMode.ShadowsOnly ? shadows : ShadowCastingMode.Off;
    }

    public void Dispose()
    {
        Object.Destroy(mesh);
        Object.Destroy(body);
    }

    /// <summary>A wound on a jacket is only there while the jacket is.</summary>
    void Choose(Wounds wounds, Native.Frame* frame, View view)
    {
        var corners = new List<int>();
        int first = 0;
        foreach (Wounds.Wound wound in wounds.All)
        {
            foreach ((int a, int b, int c, int from) in wound.Triangles)
            {
                if (Shows(frame, view, from)) corners.AddRange(new[] { first + a, first + b, first + c });
            }
            first += wound.Vertices.Count;
        }
        vertices = corners.Count == 0 ? new Native.Vertex[0] : wounds.All.SelectMany(wound => wound.Places).Select(where => new Native.Vertex { Texture = where }).ToArray();
        if (vertices.Length == 0) return;
        AvatarMesh.Resize(mesh, vertices.Length, corners.Count);
        fixed (int* indices = corners.ToArray()) mesh.InternalSetIndexBufferData((IntPtr)indices, 0, 0, corners.Count, sizeof(int), AvatarMesh.AsIs);
        var all = new SubMeshDescriptor(0, corners.Count) { bounds = AvatarMesh.Reach, vertexCount = vertices.Length };
        mesh.SetAllSubMeshesAtOnceFromNativeArray((IntPtr)(&all), 0, 1, AvatarMesh.AsIs);
        mesh.bounds = AvatarMesh.Reach;
    }

    static bool Shows(Native.Frame* frame, View view, int triangle)
    {
        for (int i = 0; i < frame->DrawCount; i++)
        {
            Native.Draw draw = frame->Draws[i];
            if (triangle >= draw.FirstIndex && triangle < draw.FirstIndex + draw.IndexCount) return (draw.Views & view) != 0;
        }
        return false;
    }

    static Material Of(Paint paint)
    {
        if (Materials.TryGetValue(paint, out Material? known) && known != null) return known;
        var material = new Material(paint.Cutout) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        material.SetColor(paint.Color, Color.white);
        material.SetFloat(paint.Cutoff, 0.5f);
        material.SetTexture(paint.Texture, Splash());
        return Materials[paint] = material;
    }

    /// <summary>A dark hole in the middle of a stain, and drops around it.</summary>
    static Texture2D Splash()
    {
        var random = new System.Random(7);
        float Any(float least, float most) => least + (float)random.NextDouble() * (most - least);
        // Where each drop is and how large, 1 being half of the picture.
        var drops = Enumerable.Range(0, 34).Select(i =>
        {
            float angle = Any(0, 6.283f), away = i < 14 ? Any(0.1f, 0.3f) : Any(0.4f, 0.88f);
            return (X: Mathf.Cos(angle) * away, Y: Mathf.Sin(angle) * away, Size: i < 14 ? Any(0.12f, 0.24f) : Any(0.015f, 0.065f));
        }).Append((X: 0, Y: 0, Size: 0.3f)).ToArray();

        var pixels = new byte[Pixels * Pixels * 4];
        for (int i = 0; i < Pixels * Pixels; i++)
        {
            float x = (i % Pixels + 0.5f) / Pixels * 2 - 1, y = (i / Pixels + 0.5f) / Pixels * 2 - 1;
            float inside = drops.Max(drop => drop.Size - Distance(x - drop.X, y - drop.Y)), middle = Mathf.Clamp01(Distance(x, y) / 0.22f);
            // The colour goes on past the edge, or far away, where the picture is small, wounds would get a pale rim.
            (pixels[i * 4], pixels[i * 4 + 1], pixels[i * 4 + 2]) = ((byte)Mathf.Lerp(28, 104, middle * middle), (byte)Mathf.Lerp(2, 6, middle), (byte)Mathf.Lerp(2, 7, middle));
            pixels[i * 4 + 3] = (byte)(Mathf.Clamp01(0.5f + inside * Pixels / 4) * 255);
        }
        fixed (byte* first = pixels)
        {
            Texture2D picture = Wardrobe.Load(new Native.Image { Pixels = (IntPtr)first, Width = Pixels, Height = Pixels });
            picture.wrapMode = TextureWrapMode.Clamp;
            return picture;
        }

        static float Distance(float x, float y) => Mathf.Sqrt(x * x + y * y);
    }
}

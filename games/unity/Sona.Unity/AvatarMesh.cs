using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>Draws one avatar. The engine's vertices go into the mesh by pointer, because arrays, spans and generic calls are slow or
/// missing in games that Unity compiled to native code.</summary>
sealed unsafe class AvatarMesh : IDisposable
{
    public const MeshUpdateFlags AsIs = MeshUpdateFlags.DontValidateIndices | MeshUpdateFlags.DontRecalculateBounds | MeshUpdateFlags.DontNotifyMeshUsers;
    /// <summary>Avatars change shape every frame, so their bounds are simply large enough for any pose. In metres around the feet.</summary>
    public static readonly Bounds Reach = new(Vector3.up, Vector3.one * 8);

    readonly Paint paint;
    readonly GameObject body = new("Sona Avatar");
    readonly MeshFilter filter;
    readonly MeshRenderer renderer;
    /// <summary>Draws the same mesh once more, for <see cref="Paint.Outline"/>.</summary>
    readonly MeshRenderer? outline;
    Mesh? mesh;
    Wardrobe? wardrobe;
    Material[] materials = new Material[0];
    Material? disguise;
    ulong model;
    uint look;
    View view;

    public AvatarMesh(Paint paint)
    {
        this.paint = paint;
        Object.DontDestroyOnLoad(body);
        filter = body.AddComponent<MeshFilter>();
        renderer = body.AddComponent<MeshRenderer>();
        Renderers = new[] { renderer };
        if (paint.Outline == null) return;
        var line = new GameObject("Sona Outline");
        line.transform.SetParent(body.transform, false);
        line.AddComponent<MeshFilter>();
        outline = line.AddComponent<MeshRenderer>();
        outline.shadowCastingMode = ShadowCastingMode.Off;
        Renderers = new[] { renderer, outline };
    }

    public MeshRenderer Renderer => renderer;

    /// <summary>True when the game has destroyed what <see cref="Hold"/> hung the mesh on.</summary>
    public bool Gone => body == null;

    /// <summary>Hangs the mesh on something where it is now, or on nothing again.</summary>
    public void Hold(Transform? by)
    {
        if (body.transform.parent != by) body.transform.SetParent(by, true);
    }

    /// <summary>The avatar itself, and the line around it.</summary>
    public MeshRenderer[] Renderers { get; }

    /// <summary>How often the materials changed.</summary>
    public int Changes { get; private set; }

    /// <summary>How high the avatar reaches above its feet, ears and hats included. It does not shrink when the avatar crouches.</summary>
    public float Top { get; private set; }

    public bool Visible
    {
        get => body.activeSelf;
        set
        {
            if (body.activeSelf != value) body.SetActive(value);
        }
    }

    /// <summary>Worn over the whole avatar instead of its own materials, such as the shimmer of somebody invisible.</summary>
    public Material? Disguise
    {
        set
        {
            if (disguise == value) return;
            disguise = value;
            Dress();
        }
    }

    public void Draw(uint character, Native.Frame* frame, View view, int layer, ShadowCastingMode shadows, Matrix4x4 place)
    {
        bool changed = this.view != view || look != frame->Look;
        if (model != frame->Model || mesh == null)
        {
            Load(character, frame);
            changed = true;
        }
        if (changed)
        {
            Choose(frame, view);
            look = frame->Look;
            this.view = view;
            var vertices = (Native.Vertex*)frame->Vertices;
            for (int i = 0; i < frame->VertexCount; i++) Top = Mathf.Max(Top, vertices[i].Place.y);
        }
        wardrobe!.Update();
        mesh!.InternalSetVertexBufferData(0, frame->Vertices, 0, 0, frame->VertexCount, sizeof(Native.Vertex), AsIs);

        Put(body.transform, place);
        body.layer = layer;
        renderer.shadowCastingMode = shadows;
        if (outline == null) return;
        outline.gameObject.layer = layer;
        outline.enabled = shadows != ShadowCastingMode.ShadowsOnly && disguise == null;
    }

    public void Dispose()
    {
        wardrobe?.Release();
        Object.Destroy(mesh);
        Object.Destroy(body);
    }

    void Load(uint character, Native.Frame* frame)
    {
        Native.Model* source = Native.sona_model(character);
        Wardrobe next = Wardrobe.Of(frame->Model, source, paint);
        wardrobe?.Release();
        wardrobe = next;
        model = frame->Model;
        Top = 0;

        Object.Destroy(mesh);
        mesh = new Mesh { hideFlags = HideFlags.DontUnloadUnusedAsset };
        mesh.MarkDynamic();
        Resize(mesh, frame->VertexCount, source->IndexCount);

        // Unity shows triangles whose corners run clockwise, the engine's run the other way.
        int* indices = (int*)Marshal.AllocHGlobal(source->IndexCount * sizeof(int));
        for (int i = 0; i < source->IndexCount; i += 3)
        {
            indices[i] = source->Indices[i];
            indices[i + 1] = source->Indices[i + 2];
            indices[i + 2] = source->Indices[i + 1];
        }
        mesh.InternalSetIndexBufferData((IntPtr)indices, 0, 0, source->IndexCount, sizeof(int), AsIs);
        Marshal.FreeHGlobal((IntPtr)indices);
        filter.sharedMesh = mesh;
        if (outline != null) outline.GetComponent<MeshFilter>().sharedMesh = mesh;
    }

    /// <summary>Puts something at a place in the world. Unity itself takes the matrix of a body in a mirror apart as if it were not mirrored.</summary>
    public static void Put(Transform thing, Matrix4x4 place)
    {
        Vector3 right = place.GetColumn(0), up = place.GetColumn(1), forward = place.GetColumn(2);
        thing.SetPositionAndRotation(place.GetColumn(3), Quaternion.LookRotation(forward, up));
        Vector3 size = thing.parent == null ? Vector3.one : thing.parent.lossyScale;
        thing.localScale = new Vector3((Skeleton.IsMirrored(place) ? -right.magnitude : right.magnitude) / size.x, up.magnitude / size.y, forward.magnitude / size.z);
    }

    /// <summary>Makes room for vertices like <see cref="Native.Vertex"/>.</summary>
    public static void Resize(Mesh mesh, int vertices, int indices)
    {
        var layout = stackalloc VertexAttributeDescriptor[3]
        {
            new(VertexAttribute.Position, VertexAttributeFormat.Float32, 3),
            new(VertexAttribute.Normal, VertexAttributeFormat.Float32, 3),
            new(VertexAttribute.TexCoord0, VertexAttributeFormat.Float32, 2),
        };
        mesh.SetVertexBufferParamsFromPtr(vertices, (IntPtr)layout, 3);
        mesh.SetIndexBufferParams(indices, IndexFormat.UInt32);
    }

    /// <summary>Makes a submesh of every run that <paramref name="view"/> shows.</summary>
    void Choose(Native.Frame* frame, View view)
    {
        var chosen = new List<Material>();
        var runs = stackalloc SubMeshDescriptor[frame->DrawCount];
        int solid = 0;
        // The solid ones come first, because the line only goes around those: a renderer with fewer materials leaves out the last submeshes.
        for (int k = 0; k < frame->DrawCount * 2; k++)
        {
            int i = k % frame->DrawCount;
            Native.Draw draw = frame->Draws[i];
            if (wardrobe!.Solid[draw.Material] != k < frame->DrawCount) continue;
            if (view == View.Head ? (draw.Views & (View.Full | View.Headless)) != View.Full : (draw.Views & view) == 0) continue;
            runs[chosen.Count] = new SubMeshDescriptor(draw.FirstIndex, draw.IndexCount) { bounds = Reach, vertexCount = frame->VertexCount };
            chosen.Add(wardrobe.Materials[draw.Material]);
            if (wardrobe.Solid[draw.Material]) solid++;
        }
        // All at once, because a lower subMeshCount cuts off indices and crashes Unity when a toggle hides something.
        mesh!.SetAllSubMeshesAtOnceFromNativeArray((IntPtr)runs, 0, chosen.Count, AsIs);
        // Last, because new submeshes reset it.
        mesh.bounds = Reach;
        materials = chosen.ToArray();
        Dress();
        if (outline != null) outline.sharedMaterials = Enumerable.Repeat(paint.Outline!, solid).ToArray();
        Changes++;
    }

    void Dress() => renderer.sharedMaterials = disguise == null ? materials : Enumerable.Repeat(disguise, materials.Length).ToArray();
}

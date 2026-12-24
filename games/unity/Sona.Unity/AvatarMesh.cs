using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>Draws one avatar. The engine's vertices go into the mesh by pointer, because arrays, spans and generic calls are slow or
/// missing in games that Unity compiled to native code.</summary>
sealed unsafe class AvatarMesh : IDisposable
{
    const int Stride = 32;
    const MeshUpdateFlags AsIs = MeshUpdateFlags.DontValidateIndices | MeshUpdateFlags.DontRecalculateBounds | MeshUpdateFlags.DontNotifyMeshUsers;
    /// <summary>Avatars change shape every frame, so their bounds are simply large enough for any pose. In metres around the feet.</summary>
    static readonly Bounds Reach = new(Vector3.up, Vector3.one * 8);

    readonly Paint paint;
    readonly GameObject body = new("Sona Avatar");
    readonly MeshFilter filter;
    readonly MeshRenderer renderer;
    Mesh? mesh;
    Wardrobe? wardrobe;
    ulong model;
    uint look;
    View view;

    public AvatarMesh(Paint paint)
    {
        this.paint = paint;
        Object.DontDestroyOnLoad(body);
        filter = body.AddComponent<MeshFilter>();
        renderer = body.AddComponent<MeshRenderer>();
    }

    public MeshRenderer Renderer => renderer;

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
            var vertices = (float*)frame->Vertices;
            for (int i = 0; i < frame->VertexCount; i++) Top = Mathf.Max(Top, vertices[i * Stride / sizeof(float) + 1]);
        }
        mesh!.InternalSetVertexBufferData(0, frame->Vertices, 0, 0, frame->VertexCount, Stride, AsIs);

        Transform transform = body.transform;
        transform.SetPositionAndRotation(place.GetColumn(3), place.rotation);
        transform.localScale = place.lossyScale;
        body.layer = layer;
        renderer.shadowCastingMode = shadows;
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
        var layout = stackalloc VertexAttributeDescriptor[3]
        {
            new(VertexAttribute.Position, VertexAttributeFormat.Float32, 3),
            new(VertexAttribute.Normal, VertexAttributeFormat.Float32, 3),
            new(VertexAttribute.TexCoord0, VertexAttributeFormat.Float32, 2),
        };
        mesh.SetVertexBufferParamsFromPtr(frame->VertexCount, (IntPtr)layout, 3);
        mesh.SetIndexBufferParams(source->IndexCount, IndexFormat.UInt32);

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
    }

    /// <summary>Makes a submesh of every run that <paramref name="view"/> shows.</summary>
    void Choose(Native.Frame* frame, View view)
    {
        var materials = new List<Material>();
        var runs = stackalloc SubMeshDescriptor[frame->DrawCount];
        for (int i = 0; i < frame->DrawCount; i++)
        {
            Native.Draw draw = frame->Draws[i];
            if (view == View.Head ? (draw.Views & (View.Full | View.Headless)) != View.Full : (draw.Views & view) == 0) continue;
            runs[materials.Count] = new SubMeshDescriptor(draw.FirstIndex, draw.IndexCount) { bounds = Reach, vertexCount = frame->VertexCount };
            materials.Add(wardrobe!.Materials[draw.Material]);
        }
        // All at once, because a lower subMeshCount cuts off indices and crashes Unity when a toggle hides something.
        mesh!.SetAllSubMeshesAtOnceFromNativeArray((IntPtr)runs, 0, materials.Count, AsIs);
        // Last, because new submeshes reset it.
        mesh.bounds = Reach;
        renderer.sharedMaterials = materials.ToArray();
        Changes++;
    }
}

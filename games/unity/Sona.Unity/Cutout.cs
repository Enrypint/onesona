#if NETSTANDARD
using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>An avatar for a flat game, whose characters are pictures of limbs that hang on each other. It takes a picture of every limb in every
/// frame, seen from the avatar's right, and the game goes on to sort, stain and hide its limbs.</summary>
public sealed unsafe class Cutout : IDisposable
{
    /// <summary>One limb of the game's character.</summary>
    public sealed class Piece
    {
        internal readonly ulong Bones;
        /// <summary>How much larger its picture is than the limb at rest, in units of the game.</summary>
        internal readonly float Room;
        /// <summary>Its part of <see cref="mesh"/>, with the material of each run.</summary>
        internal readonly List<(int Run, int Material)> Runs = new();
        internal Rect Window;
        internal RectInt Cell;
        internal Texture2D? Texture;

        /// <summary>Takes points of the limb to where they are on the avatar: X goes forward and Y goes up from between its feet.</summary>
        public Matrix4x4 Place = Matrix4x4.identity;

        /// <summary>To draw where the limb is. Null when the avatar has nothing there. It is another one after the avatar changed.</summary>
        public Sprite? Picture { get; internal set; }

        /// <summary>What hangs on these <paramref name="bones"/>, and the <paramref name="tail"/> too if it is wanted.</summary>
        public Piece(IEnumerable<Bone> bones, float room, bool tail = false)
        {
            Bones = bones.Aggregate(tail ? Tail : 0, (all, bone) => all | 1ul << (int)bone);
            Room = room;
        }
    }

    /// <summary>The engine counts a tail as one more bone.</summary>
    const ulong Tail = 1ul << 63;
    /// <summary>A triangle belongs to a limb when a corner hangs on it as much, of 255. Around joints it belongs to both, so no gap opens.</summary>
    const byte Enough = 80;
    const int Widest = 2048;
    const float Depth = 50;
    /// <summary>The avatar faces along the X axis of the picture, and its right side looks at the camera.</summary>
    static readonly Matrix4x4 FromSide = new(new Vector4(0, 0, -1, 0), new Vector4(0, 1, 0, 0), new Vector4(1, 0, 0, 0), new Vector4(0, 0, 0, 1));
    static readonly int Times = Shader.PropertyToID("_Times"), Soft = Shader.PropertyToID("_Soft");
    static readonly string[] Textures = { "_MainTex", "_GlowTex" }, Colors = { "_Color", "_GlowColor" };
    internal static readonly Shader? Flat = Figure.Load("flat");

    readonly Character wearer;
    readonly Paint paint;
    readonly Piece[] pieces;
    readonly CommandBuffer orders = new() { name = "Sona" };
    readonly Material shrink = new(Flat) { hideFlags = HideFlags.DontUnloadUnusedAsset };
    readonly Mesh mesh = new() { hideFlags = HideFlags.DontUnloadUnusedAsset };
    Wardrobe? wardrobe;
    Material[] materials = new Material[0];
    /// <summary>For each triangle of the avatar the pieces it belongs to.</summary>
    uint[] owners = new uint[0];
    RenderTexture? large, small;
    ulong model;
    (uint, int) cut;

    /// <summary>The <paramref name="wearer"/> has to be updated first in every frame.</summary>
    public Cutout(Character wearer, Paint paint, Piece[] pieces)
    {
        (this.wearer, this.paint, this.pieces) = (wearer, paint, pieces);
        wearer.Visible = false;
        mesh.MarkDynamic();
    }

    /// <summary>Whether this computer can draw it.</summary>
    public static bool Works => Flat != null && Flat.isSupported && Figure.Ready;

    /// <summary>Takes the pictures, with so many <paramref name="pixels"/> to a unit of the game. With 0 there are no pixels to see.</summary>
    public void Draw(int pixels)
    {
        Native.Frame* frame = wearer.Frame;
        if (frame == null) return;
        bool isNew = model != frame->Model;
        if (isNew) Load(frame);
        mesh.InternalSetVertexBufferData(0, frame->Vertices, 0, 0, frame->VertexCount, sizeof(Native.Vertex), AvatarMesh.AsIs);
        // In both cases the picture is taken with 64 pixels to a unit. That is more than any screen shows.
        int density = pixels == 0 ? 32 : pixels, times = Mathf.Max(64 / density, 1);
        if (isNew || cut != (frame->Look, pixels)) Cut(frame, density, times);
        cut = (frame->Look, pixels);
        if (large == null) return;

        orders.Clear();
        orders.SetRenderTarget(large);
        orders.ClearRenderTarget(true, true, Color.clear);
        foreach (Piece piece in pieces.Where(piece => piece.Picture != null))
        {
            Rect window = piece.Window;
            orders.SetViewport(new Rect(piece.Cell.x * times, piece.Cell.y * times, piece.Cell.width * times, piece.Cell.height * times));
            // Cameras of Unity look along Z, those of its shaders the other way.
            Matrix4x4 view = Matrix4x4.TRS(Vector3.back * Depth, Quaternion.identity, new Vector3(1, 1, -1)) * piece.Place.inverse;
            orders.SetViewProjectionMatrices(view, Matrix4x4.Ortho(window.xMin, window.xMax, window.yMin, window.yMax, 0.1f, Depth * 2));
            foreach ((int run, int material) in piece.Runs) orders.DrawMesh(mesh, FromSide, materials[material], run, 0);
        }
        shrink.SetFloat(Times, times);
        shrink.SetFloat(Soft, pixels == 0 ? 1 : 0);
        orders.Blit(large, small, shrink, 1);
        foreach (Piece piece in pieces.Where(piece => piece.Picture != null))
        {
            orders.CopyTexture(small, 0, 0, piece.Cell.x, piece.Cell.y, piece.Cell.width, piece.Cell.height, piece.Texture, 0, 0, 0, 0);
        }
        Graphics.ExecuteCommandBuffer(orders);
    }

    public void Dispose()
    {
        Clear();
        Undress();
        Object.Destroy(mesh);
        Object.Destroy(shrink);
        orders.Release();
    }

    void Undress()
    {
        foreach (Material material in materials) Object.Destroy(material);
        materials = new Material[0];
        wardrobe?.Release();
    }

    void Load(Native.Frame* frame)
    {
        Native.Model* source = Native.sona_model(wearer.Id);
        Wardrobe next = Wardrobe.Of(frame->Model, source, paint);
        Undress();
        wardrobe = next;
        model = frame->Model;
        materials = next.Materials.Select(Copy).ToArray();
        mesh.SetVertexBufferParams(0);

        owners = new uint[source->IndexCount / 3];
        var shares = new byte[frame->VertexCount];
        for (int i = 0; i < pieces.Length; i++)
        {
            fixed (byte* start = shares)
            {
                if (!Native.sona_shares(wearer.Id, pieces[i].Bones, start, (IntPtr)shares.Length)) continue;
            }
            for (int k = 0; k < owners.Length; k++)
            {
                int* corners = source->Indices + k * 3;
                if (shares[corners[0]] >= Enough || shares[corners[1]] >= Enough || shares[corners[2]] >= Enough) owners[k] |= 1u << i;
            }
        }
        AvatarMesh.Resize(mesh, frame->VertexCount, 0);
    }

    static Material Copy(Material original)
    {
        Material own = Figure.Own(original);
        var copy = new Material(Flat) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        foreach (string name in Textures) copy.SetTexture(name, own.GetTexture(name));
        foreach (string name in Colors) copy.SetColor(name, own.GetColor(name));
        copy.SetFloat("_Cutoff", own.GetFloat("_Cutoff"));
        return copy;
    }

    /// <summary>Gives every piece its triangles and a picture that is large enough for them.</summary>
    void Cut(Native.Frame* frame, int density, int times)
    {
        Clear();
        Native.Model* source = Native.sona_model(wearer.Id);
        var vertices = (Native.Vertex*)frame->Vertices;
        var indices = new List<int>();
        var runs = new List<SubMeshDescriptor>();
        for (int i = 0; i < pieces.Length; i++)
        {
            Piece piece = pieces[i];
            Matrix4x4 toLimb = piece.Place.inverse * FromSide;
            Vector2 least = Vector2.one * float.MaxValue, most = Vector2.one * float.MinValue;
            for (int k = 0; k < frame->DrawCount; k++)
            {
                Native.Draw draw = frame->Draws[k];
                if ((draw.Views & View.Full) == 0) continue;
                int start = indices.Count;
                for (int first = draw.FirstIndex; first < draw.FirstIndex + draw.IndexCount; first += 3)
                {
                    if ((owners[first / 3] >> i & 1) == 0) continue;
                    // Unity shows triangles whose corners run clockwise, the engine's run the other way.
                    foreach (int corner in new[] { 0, 2, 1 })
                    {
                        int vertex = source->Indices[first + corner];
                        Vector2 place = toLimb.MultiplyPoint3x4(vertices[vertex].Place);
                        (least, most) = (Vector2.Min(least, place), Vector2.Max(most, place));
                        indices.Add(vertex);
                    }
                }
                if (indices.Count == start) continue;
                piece.Runs.Add((runs.Count, draw.Material));
                runs.Add(new SubMeshDescriptor(start, indices.Count - start) { bounds = AvatarMesh.Reach, vertexCount = frame->VertexCount });
            }
            if (piece.Runs.Count == 0) continue;
            // Whole pixels, and the middle of the limb between two of them, as in the game's own pictures.
            Vector2Int from = Vector2Int.FloorToInt((least - Vector2.one * piece.Room) * density), to = Vector2Int.CeilToInt((most + Vector2.one * piece.Room) * density);
            Vector2Int size = Vector2Int.Min(to - from, Vector2Int.one * (Widest / times));
            piece.Window = new Rect((Vector2)from / density, (Vector2)size / density);
            piece.Cell = new RectInt(Vector2Int.zero, size);
        }
        mesh.SetIndexBufferParams(indices.Count, IndexFormat.UInt32);
        mesh.SetIndexBufferData(indices, 0, 0, indices.Count, AvatarMesh.AsIs);
        mesh.SetSubMeshes(runs, AvatarMesh.AsIs);
        mesh.bounds = AvatarMesh.Reach;

        Piece[] shown = pieces.Where(piece => piece.Runs.Count > 0).OrderByDescending(piece => piece.Cell.height).ToArray();
        if (shown.Length == 0) return;
        int width = Widest / times, x = 0, y = 0, row = 0;
        foreach (Piece piece in shown)
        {
            RectInt cell = piece.Cell;
            if (x + cell.width > width) (x, y, row) = (0, y + row, 0);
            piece.Cell = new RectInt(x, y, cell.width, cell.height);
            (x, row) = (x + cell.width, Mathf.Max(row, cell.height));

            piece.Texture = new Texture2D(cell.width, cell.height, TextureFormat.RGBA32, false) { hideFlags = HideFlags.DontUnloadUnusedAsset, wrapMode = TextureWrapMode.Clamp, filterMode = times > 2 ? FilterMode.Point : FilterMode.Bilinear };
            piece.Texture.Apply(false, true);
            Vector2 middle = -piece.Window.min / piece.Window.size;
            piece.Picture = Sprite.Create(piece.Texture, new Rect(0, 0, cell.width, cell.height), middle, density, 0, SpriteMeshType.FullRect, Vector4.zero, false);
            piece.Picture.hideFlags = HideFlags.DontUnloadUnusedAsset;
        }
        large = new RenderTexture(width * times, (y + row) * times, 24) { hideFlags = HideFlags.DontUnloadUnusedAsset, filterMode = FilterMode.Point };
        small = new RenderTexture(width, y + row, 0) { hideFlags = HideFlags.DontUnloadUnusedAsset, filterMode = FilterMode.Point };
    }

    void Clear()
    {
        foreach (Piece piece in pieces)
        {
            piece.Runs.Clear();
            Object.Destroy(piece.Picture);
            Object.Destroy(piece.Texture);
            (piece.Picture, piece.Texture) = (null, null);
        }
        Object.Destroy(large);
        Object.Destroy(small);
        (large, small) = (null, null);
    }
}
#endif

#if NETSTANDARD
using System.Collections.Generic;
using System.IO;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>Draws avatars for the menu, the wheel and the doll with a shader of our own, because the shaders of some games only work inside
/// the renderer that belongs to them. Games compiled with IL2CPP do without it, see <see cref="Stage"/>.</summary>
static class Figure
{
    static readonly Shader? shader = Load("figure");
    static readonly Dictionary<Material, Material> materials = new();
    static readonly List<Material> originals = new();
    static CommandBuffer? orders;
    static readonly string[] Colors = { "_BaseColor", "_Color" };

    public static bool Ready => shader != null;

    /// <summary>What an avatar can wear when no camera of the game ever sees it.</summary>
    public static Material Blank() => new(shader) { hideFlags = HideFlags.DontUnloadUnusedAsset };

    /// <summary>Says how to draw a material of an avatar. Others are drawn with their main texture and colour.</summary>
    public static void Learn(Material original, Texture texture, Color color, float cutoff, Texture glowTexture, Color glow)
    {
        if (!Ready) return;
        Material own = materials[original] = new Material(shader) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        own.SetTexture("_MainTex", texture);
        own.SetColor("_Color", color);
        own.SetFloat("_Cutoff", cutoff);
        own.SetTexture("_GlowTex", glowTexture);
        own.SetColor("_GlowColor", glow);
    }

    public static void Forget(Material original)
    {
        if (materials.Remove(original, out Material own)) Object.Destroy(own);
    }

    public static void Draw(RenderTexture picture, Matrix4x4 camera, float fieldOfView, float near, float far, List<MeshRenderer> shown)
    {
        orders ??= new CommandBuffer { name = "Sona" };
        orders.Clear();
        orders.SetRenderTarget(picture);
        orders.ClearRenderTarget(true, true, Color.clear);
        // Cameras of Unity look along Z, those of its shaders the other way.
        orders.SetViewProjectionMatrices(Matrix4x4.Scale(new Vector3(1, 1, -1)) * camera.inverse, Matrix4x4.Perspective(fieldOfView, (float)picture.width / picture.height, near, far));
        foreach (MeshRenderer one in shown)
        {
            Mesh mesh = one.GetComponent<MeshFilter>().sharedMesh;
            if (!one.enabled || mesh == null) continue;
            one.GetSharedMaterials(originals);
            for (int i = 0; i < Mathf.Min(mesh.subMeshCount, originals.Count); i++)
            {
                if (originals[i] != null) orders.DrawMesh(mesh, one.transform.localToWorldMatrix, Own(originals[i]), i, 0);
            }
        }
        Graphics.ExecuteCommandBuffer(orders);
    }

    public static Material Own(Material original)
    {
        if (!materials.ContainsKey(original))
        {
            string? color = System.Array.Find(Colors, original.HasProperty);
            Learn(original, original.mainTexture, color == null ? Color.white : original.GetColor(color), 0, Texture2D.whiteTexture, Color.clear);
        }
        return materials[original];
    }

    /// <summary>Loads one of the shaders in the folder <c>figure</c>.</summary>
    public static Shader? Load(string name)
    {
        using Stream file = typeof(Figure).Assembly.GetManifestResourceStream(name);
        using var bytes = new MemoryStream();
        file.CopyTo(bytes);
        AssetBundle bundle = AssetBundle.LoadFromMemory(bytes.ToArray());
        Shader? found = bundle == null ? null : bundle.LoadAllAssets<Shader>()[0];
        if (bundle != null) bundle.Unload(false);
        return found != null && found.isSupported ? found : null;
    }
}
#endif

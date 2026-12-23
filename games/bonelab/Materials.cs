using System.Collections.Generic;
using System.Linq;
using Sona.Unity;
using UnityEngine;
using Avatar = Il2CppSLZ.VRMK.Avatar;

namespace Sona.Bonelab;

/// <summary>Paints avatars with the shaders that the game's own avatars use.</summary>
static class Materials
{
    static readonly string[] Skin = { "SLZ/LitMAS/LitMAS Posespace", "SLZ/LitMAS/LitMAS Standard" };
    /// <summary>The game's skin shaders cannot draw holes.</summary>
    const string WithHoles = "Universal Render Pipeline/Lit (PBR Workflow)";
    const string Holes = "_ALPHATEST_ON";
    /// <summary>Metal, light from around and smoothness, in the shaders' own order.</summary>
    static readonly Color Matte = new(0, 1, 0.2f);

    static Paint? paint;
    static Shader? skin, holes;

    /// <summary>What <paramref name="avatar"/> is drawn with certainly works in this level. A level that ends takes its shaders along.</summary>
    public static Paint Of(Avatar avatar)
    {
        if (paint != null && skin != null && holes != null) return paint;
        IEnumerable<Shader> loaded = Resources.FindObjectsOfTypeAll<Shader>();
        IEnumerable<Shader> worn = avatar.GetComponentsInChildren<Renderer>(true)
            .SelectMany(renderer => renderer.sharedMaterials).Where(material => material != null).Select(material => material.shader);
        Shader any = Shader.Find(WithHoles);
        skin = worn.Concat(loaded).FirstOrDefault(shader => Skin.Contains(shader.name)) ?? any;
        // Levels can bring a smaller copy of a shader under the same name.
        holes = loaded.FirstOrDefault(shader => shader.name == WithHoles && shader.keywordSpace.keywordNames.Contains(Holes)) ?? skin;
        return paint = new Paint { Opaque = Opaque(skin), Cutout = Cutout(holes), Texture = "_BaseMap", Color = "_BaseColor" };
    }

    static Material Opaque(Shader shader)
    {
        var matte = new Texture2D(1, 1, TextureFormat.RGBA32, false, true) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        matte.SetPixel(0, 0, Matte);
        matte.Apply();
        var material = new Material(shader) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        material.SetTexture("_MetallicGlossMap", matte);
        // Glowing is on for all and black, because the shared library switches it by colour.
        material.SetFloat("_Emission", 1);
        material.SetFloat("_EmissionFalloff", 0);
        material.SetColor("_EmissionColor", Color.black);
        return material;
    }

    static Material Cutout(Shader shader)
    {
        var material = new Material(shader) { hideFlags = HideFlags.DontUnloadUnusedAsset, renderQueue = 2450 };
        material.SetFloat("_Smoothness", Matte.b);
        material.SetFloat("_AlphaClip", 1);
        material.EnableKeyword(Holes);
        return material;
    }
}

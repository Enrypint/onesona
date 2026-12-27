using System;
using System.Collections.Generic;
using UnityEngine;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>How a game paints avatars: a material of the game to copy, and the names of its properties.</summary>
public sealed class Paint
{
    const int AlphaTest = 2450;

    public Material Opaque = null!;
    /// <summary>Copied for materials with holes or see-through parts.</summary>
    public Material Cutout = null!;
    public string Texture = "_MainTex";
    public string Color = "_Color";
    public string Cutoff = "_Cutoff";
    /// <summary>Set to 0 to show both sides of a triangle.</summary>
    public string Sides = "_Cull";
    public string EmissionKeyword = "_EMISSION";
    /// <summary>For a shader that has to be told that a texture says where it glows.</summary>
    public string? EmissionMapKeyword;
    /// <summary>False when the game has no shader for something that glows and has holes.</summary>
    public bool CutoutGlows = true;
    public string EmissionColor = "_EmissionColor";
    public string EmissionTexture = "_EmissionMap";
    /// <summary>Multiplied with every colour, for a game whose light would change them too much. It can change at any time.</summary>
    public Color Tint = UnityEngine.Color.white;
    /// <summary>For a game that draws a line around its characters: a material that draws the line and nothing else.</summary>
    public Material? Outline;

    /// <summary>For a game with Unity's built-in renderer.</summary>
    public static Paint BuiltIn() => new() { Opaque = Make("Standard", "_Glossiness", false), Cutout = Make("Standard", "_Glossiness", true) };

    /// <summary>For a game with Unity's Universal Render Pipeline.</summary>
    public static Paint Universal()
    {
        const string shader = "Universal Render Pipeline/Lit";
        return new() { Opaque = Make(shader, "_Smoothness", false), Cutout = Make(shader, "_Smoothness", true), Texture = "_BaseMap", Color = "_BaseColor" };
    }

#if NETSTANDARD
    /// <summary>For a flat game, which shows avatars only as a <see cref="Cutout"/> and in the menu.</summary>
    public static Paint Flat() => new() { Opaque = Figure.Blank(), Cutout = Figure.Blank() };
#endif

    static Material Make(string shader, string smoothness, bool holes)
    {
        var material = new Material(Shader.Find(shader)) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        material.SetFloat(smoothness, 0.1f);
        if (!holes) return material;
        material.SetFloat("_AlphaClip", 1);
        material.EnableKeyword("_ALPHATEST_ON");
        material.renderQueue = AlphaTest;
        return material;
    }
}

/// <summary>The textures and materials of one avatar, shared by everybody who wears it.</summary>
sealed unsafe class Wardrobe
{
    static readonly Dictionary<(ulong, Paint), Wardrobe> Open = new();

    readonly (ulong, Paint) key;
    readonly Texture2D[] textures;
    readonly Color[] colors;
    Color tint = Color.white;
    int users;

    public readonly Material[] Materials;
    /// <summary>Which of them have no holes.</summary>
    public readonly bool[] Solid;

    Wardrobe((ulong, Paint) key, Native.Model* model)
    {
        this.key = key;
        textures = new Texture2D[model->ImageCount];
        for (int i = 0; i < textures.Length; i++) textures[i] = Load(model->Images[i]);
        Materials = new Material[model->MaterialCount];
        Solid = new bool[Materials.Length];
        colors = new Color[Materials.Length];
        for (int i = 0; i < Materials.Length; i++) (Materials[i], Solid[i], colors[i]) = (Make(model->Materials[i], key.Item2), model->Materials[i].Alpha == Native.Alpha.Opaque, model->Materials[i].Color);
    }

    public static Wardrobe Of(ulong number, Native.Model* model, Paint paint)
    {
        if (!Open.TryGetValue((number, paint), out Wardrobe? wardrobe))
        {
            Open[(number, paint)] = wardrobe = new Wardrobe((number, paint), model);
        }
        wardrobe.users++;
        return wardrobe;
    }

    /// <summary>Follows <see cref="Paint.Tint"/>.</summary>
    public void Update()
    {
        Paint paint = key.Item2;
        if (tint == paint.Tint) return;
        tint = paint.Tint;
        for (int i = 0; i < Materials.Length; i++) Materials[i].SetColor(paint.Color, colors[i] * tint);
    }

    public void Release()
    {
        if (--users > 0) return;
        Open.Remove(key);
        foreach (Material material in Materials)
        {
#if NETSTANDARD
            Figure.Forget(material);
#endif
            Object.Destroy(material);
        }
        foreach (Texture2D texture in textures) Object.Destroy(texture);
    }

    /// <summary>The first row in memory is at v = 0, which is where the engine's texture coordinates expect the top row.</summary>
    public static Texture2D Load(Native.Image image)
    {
        var texture = new Texture2D(image.Width, image.Height, TextureFormat.RGBA32, true, false)
        {
            hideFlags = HideFlags.DontUnloadUnusedAsset,
            anisoLevel = 4,
        };
        long size = image.Width * image.Height * 4L;
        Buffer.MemoryCopy((void*)image.Pixels, (void*)texture.GetWritableImageData(0), size, size);
        texture.Apply(true, true);
        return texture;
    }

    Material Make(Native.Material source, Paint paint)
    {
        bool solid = source.Alpha == Native.Alpha.Opaque;
        var material = new Material(solid ? paint.Opaque : paint.Cutout) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        Texture2D Find(int texture) => texture < 0 ? Texture2D.whiteTexture : textures[texture];
        float cutoff = solid ? 0 : source.Alpha == Native.Alpha.Cutout ? source.AlphaCutoff : 0.5f;
        material.SetColor(paint.Color, source.Color);
        material.SetTexture(paint.Texture, Find(source.Texture));
        if (!solid) material.SetFloat(paint.Cutoff, cutoff);
        if (source.DoubleSided != 0) material.SetFloat(paint.Sides, 0);

        var glow = new Color(source.EmissiveRed, source.EmissiveGreen, source.EmissiveBlue);
        if (glow.maxColorComponent > 0 && (solid || paint.CutoutGlows))
        {
            material.EnableKeyword(paint.EmissionKeyword);
            if (paint.EmissionMapKeyword != null && source.EmissiveTexture >= 0) material.EnableKeyword(paint.EmissionMapKeyword);
            material.SetColor(paint.EmissionColor, glow.linear);
            material.SetTexture(paint.EmissionTexture, Find(source.EmissiveTexture));
        }
#if NETSTANDARD
        Figure.Learn(material, Find(source.Texture), source.Color, cutoff, Find(source.EmissiveTexture), glow);
#endif
        return material;
    }
}

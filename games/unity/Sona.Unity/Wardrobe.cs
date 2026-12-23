using System;
using System.Collections.Generic;
using UnityEngine;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>How a game paints avatars: a material of the game to copy, and the names of its properties.</summary>
public sealed class Paint
{
    public Material Opaque = null!;
    /// <summary>Copied for materials with holes or see-through parts.</summary>
    public Material Cutout = null!;
    public string Texture = "_MainTex";
    public string Color = "_Color";
    public string Cutoff = "_Cutoff";
    /// <summary>Set to 0 to show both sides of a triangle.</summary>
    public string Sides = "_Cull";
    public string EmissionKeyword = "_EMISSION";
}

/// <summary>The textures and materials of one avatar, shared by everybody who wears it.</summary>
sealed unsafe class Wardrobe
{
    static readonly Dictionary<(ulong, Paint), Wardrobe> Open = new();

    readonly (ulong, Paint) key;
    readonly Texture2D[] textures;
    int users;

    public readonly Material[] Materials;

    Wardrobe((ulong, Paint) key, Native.Model* model)
    {
        this.key = key;
        textures = new Texture2D[model->ImageCount];
        for (int i = 0; i < textures.Length; i++) textures[i] = Load(model->Images[i]);
        Materials = new Material[model->MaterialCount];
        for (int i = 0; i < Materials.Length; i++) Materials[i] = Make(model->Materials[i], key.Item2);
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

    public void Release()
    {
        if (--users > 0) return;
        Open.Remove(key);
        foreach (Material material in Materials) Object.Destroy(material);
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
        material.SetColor(paint.Color, source.Color);
        material.SetTexture(paint.Texture, source.Texture < 0 ? Texture2D.whiteTexture : textures[source.Texture]);
        if (!solid) material.SetFloat(paint.Cutoff, source.Alpha == Native.Alpha.Cutout ? source.AlphaCutoff : 0.5f);
        if (source.DoubleSided != 0) material.SetFloat(paint.Sides, 0);

        var glow = new Color(source.EmissiveRed, source.EmissiveGreen, source.EmissiveBlue);
        if (glow.maxColorComponent > 0)
        {
            material.EnableKeyword(paint.EmissionKeyword);
            material.SetColor("_EmissionColor", glow.linear);
            material.SetTexture("_EmissionMap", source.EmissiveTexture < 0 ? Texture2D.whiteTexture : textures[source.EmissiveTexture]);
        }
        return material;
    }
}

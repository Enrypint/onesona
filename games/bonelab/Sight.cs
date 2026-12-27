using System;
using Sona.Unity;
using UnityEngine;
using UnityEngine.Rendering;

namespace Sona.Bonelab;

/// <summary>What the players see of themselves. Avatars differ in what their authors meant to be seen, so every one has its own choices.</summary>
static class Sight
{
    /// <summary>How many degrees the tip of the muzzle is below the middle of the view, for the choices after "off".</summary>
    static readonly float[] Heights = { 32, 24, 16 };
    static readonly string[] English = { "low", "middle", "high" }, Russian = { "низко", "средне", "высоко" };

    static Character? muzzle;
    static Skeleton? skeleton;

    static bool Body
    {
        get => Engine.State.OptionOfAvatar("body", true);
        set => Engine.SetOptionOfAvatar("body", value);
    }

    static bool Collar
    {
        get => Engine.State.OptionOfAvatar("collar", false);
        set => Engine.SetOptionOfAvatar("collar", value);
    }

    /// <summary>0 is off.</summary>
    static int Muzzle
    {
        get => Mathf.Clamp(Engine.State.OptionOfAvatar("muzzle", 0), 0, Heights.Length);
        set => Engine.SetOptionOfAvatar("muzzle", (value + Heights.Length + 1) % (Heights.Length + 1));
    }

    /// <summary>What the player's own avatar shows them.</summary>
    public static View View => !Body ? View.Arms : Collar ? View.Headless : View.Open;

    /// <summary>The lines of the settings, by their label, value, whether they are on, and what a step does.</summary>
    public static (string Label, string Value, bool? On, Action<int> Step)[] Lines(bool hasMuzzle)
    {
        var body = Switch(Texts.Pick("See my body", "Видеть своё тело"), Body, () => Body = !Body);
        var collar = Switch(Texts.Pick("See my collar", "Видеть свой воротник"), Collar, () => Collar = !Collar);
        if (!hasMuzzle) return new[] { body, collar };
        string height = Muzzle == 0 ? Texts.Get("off") : Texts.Pick(English[Muzzle - 1], Russian[Muzzle - 1]);
        return new[] { body, collar, (Texts.Pick("See my nose", "Видеть свой нос"), height, null, by => Muzzle += by) };
    }

    static (string, string, bool?, Action<int>) Switch(string label, bool on, Action turn) => (label, Texts.Get(on ? "on" : "off"), on, _ => turn());

    /// <summary>Call every frame after the player with the bones of their body, or with null when they wear no avatar.</summary>
    public static void Update(Skeleton? own, Paint paint, int layer, float seconds)
    {
        Camera camera = Camera.main;
        bool isWanted = own != null && camera != null && Muzzle > 0;
        if (muzzle != null && (!isWanted || own != skeleton))
        {
            muzzle.Dispose();
            muzzle = null;
        }
        if (!isWanted) return;
        if (muzzle == null) (muzzle, skeleton) = (Character.Me(own!, paint), own);
        (muzzle.LookOver, muzzle.Shadows, muzzle.Layer) = ((camera!.transform, Heights[Muzzle - 1]), ShadowCastingMode.Off, layer);
        muzzle.Update(seconds);
    }
}

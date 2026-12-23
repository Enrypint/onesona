using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>The toggles of the worn avatar as a ring around it, open for as long as a key is held. The avatar tries on what the mouse
/// points at, and letting go keeps it.</summary>
sealed class Wheel
{
    const int Places = 10;
    /// <summary>The first two are parts of half the ring's size.</summary>
    const float Inside = 0.6f, Names = 0.8f, Size = 720, Darkness = 0.45f, ChosenScale = 1.2f;
    /// <summary>Not Unity's own constant, which some games lack.</summary>
    const float FullTurn = (float)(2 * Math.PI);

    readonly Look look;
    readonly Paint paint;
    readonly int stageLayer;
    RectTransform? layer, words;
    RawImage? ring;
    Preview? preview;
    Vector2 aim;
    int page, chosen;
    (int, int, State?) drawn;

    public Wheel(Look look, Paint paint, int stageLayer) => (this.look, this.paint, this.stageLayer) = (look, paint, stageLayer);

    /// <summary>Call every frame. Returns whether the wheel is open.</summary>
    public bool Update(bool held, Vector2 mouse, float seconds)
    {
        IReadOnlyList<Toggle> all = Engine.State.Toggles;
        if (held && layer == null) Open();
        if (layer == null) return false;
        if (!held)
        {
            if (chosen >= 0 && chosen < all.Count) Engine.Set(all[chosen], !all[chosen].On);
            Close();
            return false;
        }

        int pages = Math.Max(1, (all.Count + Places - 1) / Places);
        page = ((page - Math.Sign(Input.mouseScrollDelta.y)) % pages + pages) % pages;
        Toggle[] shown = all.Skip(page * Places).Take(Places).ToArray();
        aim = Vector2.ClampMagnitude(aim + mouse, 1);
        int place = Native.sona_wheel_at((uint)shown.Length, aim.x, -aim.y);
        chosen = place < 0 ? -1 : page * Places + place;
        if (drawn != (page, chosen, Engine.State)) Draw(shown, place, pages);
        preview!.Show(Engine.State.Avatar, seconds, Bits(all) ^ (chosen < 0 ? 0 : 1UL << chosen));
        return true;
    }

    void Open()
    {
        layer = Look.Layer("Sona Wheel");
        Look.Box(layer, 0, 0, Look.Width, Look.Height).gameObject.AddComponent<Image>().color = new Color(0, 0, 0, Darkness);
        ring = Middle(Size);
        ring.uvRect = new Rect(0, 1, 1, -1);
        preview = new Preview(paint, stageLayer, Look.Pixels(Size * Inside), Look.Pixels(Size * Inside));
        Middle(Size * Inside).texture = preview.Picture;
        words = Look.Box(layer, 0, 0, 0, 0);
        (page, aim, drawn) = (0, Vector2.zero, default);

        RawImage Middle(float size) => Look.Box(layer, (Look.Width - size) / 2, (Look.Height - size) / 2, size, size).gameObject.AddComponent<RawImage>();
    }

    void Close()
    {
        preview!.Dispose();
        Object.Destroy(ring!.texture);
        Object.Destroy(layer!.gameObject);
        layer = null;
    }

    unsafe void Draw(Toggle[] shown, int place, int pages)
    {
        drawn = (page, chosen, Engine.State);
        Object.Destroy(ring!.texture);
        ring.enabled = shown.Length > 0;
        if (ring.enabled) ring.texture = Wardrobe.Load(*Native.sona_wheel((uint)Look.Pixels(Size), (uint)shown.Length, place, Bits(shown)));

        Look.Clear(words!);
        Vector2 middle = new Vector2(Look.Width, Look.Height) / 2;
        for (int i = 0; i < shown.Length; i++)
        {
            float angle = i * FullTurn / shown.Length;
            var away = new Vector2(Mathf.Sin(angle), -Mathf.Cos(angle));
            TextAnchor align = Mathf.Abs(away.x) < 0.2f ? TextAnchor.MiddleCenter : away.x > 0 ? TextAnchor.MiddleLeft : TextAnchor.MiddleRight;
            look.Label(words!, middle + away * Names * Size / 2, shown[i].Name, align, !shown[i].On && i != place, i == place ? ChosenScale : 1);
        }
        string effect = shown.Length == 0 ? "toggles.none" : place < 0 ? "wheel.nothing" : shown[place].On ? "wheel.off" : "wheel.on";
        look.Label(words!, middle + Vector2.up * 400, Texts.Get(effect), TextAnchor.MiddleCenter, true);
        if (pages > 1) look.Label(words!, middle + Vector2.up * 440, $"{Texts.Get("wheel.more")}  {page + 1} / {pages}", TextAnchor.MiddleCenter, true);
    }

    static ulong Bits(IEnumerable<Toggle> toggles) => toggles.Select((toggle, i) => toggle.On ? 1UL << i : 0).Aggregate(0UL, (all, bit) => all | bit);
}

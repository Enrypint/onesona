using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>What the player can do with the worn avatar, as a ring around it. The engine knows how the wheel works; this draws it and
/// tells what the keys and the mouse do. The avatar tries on what the mouse points at.</summary>
sealed class Wheel
{
    /// <summary>The first two are parts of half the ring's size.</summary>
    const float Inside = 0.6f, Names = 0.8f, Size = 720, Darkness = 0.45f, ChosenScale = 1.2f;
    /// <summary>Not Unity's own constant, which some games lack.</summary>
    const float FullTurn = (float)(2 * Math.PI);

    readonly Look look;
    readonly Paint paint;
    readonly int stageLayer;
    RectTransform? layer, words;
    Texture2D? drawing;
    Preview? preview;
    Vector2 aim;
    string title = "";
    uint drawn;
    bool held, left, right;

    public Wheel(Look look, Paint paint, int stageLayer) => (this.look, this.paint, this.stageLayer) = (look, paint, stageLayer);

    /// <summary>Call every frame with how many pixels the mouse moved. Returns whether the wheel is open, which is not <paramref name="allowed"/> in menus. After a short press of
    /// the key it stays until the next one.</summary>
    public bool Update(bool allowed, bool held, Vector2 mouse, float seconds)
    {
        bool pressed = held && !this.held, released = !held && this.held;
        this.held = held;
        if (layer == null)
        {
            if (!allowed || !pressed || !Native.sona_wheel_open()) return false;
            Open();
        }
        else if (!allowed || pressed || Keys.Pressed(KeyCode.Escape) || (released && !Native.sona_wheel_release()) || !Listen())
        {
            Close();
            return false;
        }

        // As far as a pointer would have to go.
        aim = Vector2.ClampMagnitude(aim + mouse * 2 / Look.Pixels(Size), 1);
        uint now = Native.sona_wheel_point(aim.x, -aim.y);
        if (now != drawn && !Draw())
        {
            Close();
            return false;
        }
        drawn = now;
        preview!.Show(Engine.State.Avatar, seconds, triesOn: true);
        return true;
    }

    /// <summary>Returns false when a right click closes the wheel.</summary>
    bool Listen()
    {
        (bool wasLeft, bool wasRight) = (left, right);
        (left, right) = (Keys.Click(0), Keys.Click(1));
        if (left && !wasLeft) Native.sona_wheel_press();
        int pages = -Math.Sign(Keys.Scroll());
        if (pages != 0) Native.sona_wheel_turn(pages);
        return !right || wasRight || Native.sona_wheel_back();
    }

    void Open()
    {
        layer = Look.Layer("Sona Wheel");
        Look.Box(layer, 0, 0, Look.Width, Look.Height).gameObject.AddComponent<Image>().color = new Color(0, 0, 0, Darkness);
        RawImage ring = Middle(Size);
        ring.uvRect = new Rect(0, 1, 1, -1);
        // It has the pixels of the screen and needs no smaller copies, which would take longer than the drawing.
        int pixels = Look.Pixels(Size);
        ring.texture = drawing = new Texture2D(pixels, pixels, TextureFormat.RGBA32, false, false) { hideFlags = HideFlags.DontUnloadUnusedAsset };
        preview = new Preview(paint, stageLayer, Look.Pixels(Size * Inside), Look.Pixels(Size * Inside));
        Middle(Size * Inside).texture = preview.Picture;
        words = Look.Box(layer, 0, 0, 0, 0);
        (aim, title, drawn) = (Vector2.zero, "", 0);
        // A button that is down already belongs to the game.
        (left, right) = (Keys.Click(0), Keys.Click(1));

        RawImage Middle(float size) => Look.Box(layer, (Look.Width - size) / 2, (Look.Height - size) / 2, size, size).gameObject.AddComponent<RawImage>();
    }

    void Close()
    {
        Native.sona_wheel_close();
        preview!.Dispose();
        Object.Destroy(drawing!);
        Object.Destroy(layer!.gameObject);
        layer = null;
    }

    /// <summary>Returns false when there is nothing to draw any more, because the avatar is gone.</summary>
    unsafe bool Draw()
    {
        if (Json.Parse(Marshal.PtrToStringUTF8(Native.sona_wheel_view())!) is not { } view) return false;
        Native.Image picture = *Native.sona_wheel_picture((uint)drawing!.width);
        long size = picture.Width * picture.Height * 4L;
        Buffer.MemoryCopy((void*)picture.Pixels, (void*)drawing.GetWritableImageData(0), size, size);
        drawing.Apply(false, false);

        Look.Clear(words!);
        Entry[] places = Entry.List(view, "places");
        int chosen = (int)(double)view["chosen"]!, pages = (int)(double)view["pages"]!;
        for (int i = 0; i < places.Length; i++)
        {
            float angle = i * FullTurn / places.Length;
            var away = new Vector2(Mathf.Sin(angle), -Mathf.Cos(angle));
            TextAnchor align = Mathf.Abs(away.x) < 0.2f ? TextAnchor.MiddleCenter : away.x > 0 ? TextAnchor.MiddleLeft : TextAnchor.MiddleRight;
            Say(away * Names * Size / 2, places[i].Label, align, places[i] is { Kind: "toggle", On: false } && i != chosen, i == chosen ? ChosenScale : 1);
        }

        string inside = view["title"] is Dictionary<string, object?> group ? new Entry(group).Name : "", effect = (string)view["effect"]!;
        Say(Vector2.down * 420, pages > 1 ? $"{inside}  {view["page"]} / {pages}" : inside);
        if (effect != "none") Say(Vector2.up * 400, Texts.Get(effect is "back" or "more" ? effect : "effect." + effect), faint: true);
        string hint = (bool)view["held"]! && !(bool)view["acted"]! ? "hint.click" : inside != "" ? "hint.back" : "";
        if (hint != "") Say(Vector2.up * 440, Texts.Get(hint), faint: true);
        // Whoever goes into a group should not switch at once what happens to be there.
        if (inside != title) aim = Vector2.zero;
        title = inside;
        return true;

        void Say(Vector2 place, string text, TextAnchor align = TextAnchor.MiddleCenter, bool faint = false, float scale = 1) =>
            look.Label(words!, new Vector2(Look.Width, Look.Height) / 2 + place, text, align, faint, scale);
    }
}

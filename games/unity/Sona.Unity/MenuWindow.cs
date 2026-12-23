using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>The avatar menu, the button that opens it and the toggle wheel. A game says when each may appear and how it looks.</summary>
public sealed class MenuWindow
{
    const float MinMargin = 60, MaxWidth = 1680, Column = 440, Top = 96, ListTop = 180, ListHeight = 716;
    const float PictureTop = 60, PictureHeight = 860, ButtonWidth = 280;

    readonly Look look;
    readonly Paint paint;
    readonly int stageLayer;
    readonly string remark;
    readonly Wheel wheel;
    RectTransform? window, picture, words, list, toggles, opener;
    Preview? preview;
    bool settings;

    /// <summary>Called after the menu opened or closed, for example to free the mouse.</summary>
    public event Action<bool>? Shown;

    /// <summary><paramref name="stageLayer"/> is for <see cref="Preview"/>. <paramref name="remark"/> is something this game's players should know.</summary>
    public MenuWindow(Look look, Paint paint, int stageLayer, string? remark = null)
    {
        (this.look, this.paint, this.stageLayer, this.remark) = (look, paint, stageLayer, remark ?? "");
        wheel = new Wheel(look, paint, stageLayer);
        Engine.Changed += Refresh;
    }

    public bool IsOpen => window != null;

    public void Show(bool open)
    {
        if (open == IsOpen) return;
        if (open)
        {
            Build();
        }
        else
        {
            Object.Destroy(window!.gameObject);
            window = null;
            preview!.Dispose();
            preview = null;
        }
        Shown?.Invoke(open);
    }

    /// <summary>Call every frame. <paramref name="offer"/> shows a button that opens the menu, as fits the game's own menus.</summary>
    public void Update(bool offer, KeyCode key, float seconds)
    {
        preview?.Drag(picture!, Input.mousePosition, Input.GetMouseButton(0));
        preview?.Show(Engine.State.Avatar, seconds);
        bool wanted = offer && !IsOpen;
        if (wanted == (opener != null)) return;
        if (wanted)
        {
            opener = Look.Layer("Sona Button");
            look.Press(opener, Look.Width - 320, 40, 280, $"{Texts.Get("title")} ({key})", () => Show(true));
        }
        else
        {
            Object.Destroy(opener!.gameObject);
            opener = null;
        }
    }

    /// <summary>Call every frame. Returns whether the wheel is open, during which the camera should not turn.</summary>
    public bool Spin(bool held, Vector2 mouse, float seconds) => wheel.Update(held, mouse, seconds);

    /// <summary>The avatar stands in the middle, with a column on each side.</summary>
    void Build()
    {
        float margin = Mathf.Max(MinMargin, (Look.Width - MaxWidth) / 2), right = Look.Width - margin - Column, bottom = Look.Height - Top - look.RowHeight;
        window = Look.Layer("Sona Menu");
        RectTransform all = look.Window(window, 0, 0, Look.Width, Look.Height);
        picture = Look.Box(all, margin + Column, PictureTop, right - margin - Column, PictureHeight);
        preview = new Preview(paint, stageLayer, Look.Pixels(picture.sizeDelta.x), Look.Pixels(PictureHeight));
        picture.gameObject.AddComponent<RawImage>().texture = preview.Picture;

        words = Look.Box(all, margin, 0, Look.Width - margin * 2, Look.Height);
        list = Look.List(all, margin - Look.Hang, ListTop, Column + Look.Hang * 2, ListHeight);
        toggles = Look.List(all, right - Look.Hang, ListTop, Column + Look.Hang * 2, ListHeight);
        look.Press(all, margin, bottom, ButtonWidth, Texts.Get("folder"), Menu.OpenFolder);
        look.Press(all, right, bottom, ButtonWidth, Texts.Get("close"), () => Show(false));
        Refresh();
    }

    void Refresh()
    {
        if (!IsOpen) return;
        State state = Engine.State;
        float width = words!.sizeDelta.x, right = width - Column, between = right - Column;
        Look.Clear(words);
        RectTransform tabs = Look.Box(words, 0, Top, Column, look.RowHeight);
        look.Tab(tabs, look.Tab(tabs, 0, Texts.Get("title"), !settings, () => Turn(false)) + 40, Texts.Get("settings"), settings, () => Turn(true));
        look.Heading(words, right, Top, Column, state.Avatars.FirstOrDefault(avatar => avatar.Id == state.Avatar)?.Name ?? "");
        if (state.Wearing == "ready" && state.Toggles.Count == 0) look.Text(words, right, ListTop, Column, Texts.Get("toggles.none"), faint: true);
        look.Text(words, Column, Look.Height / 2, between, state.Avatar == "" ? Texts.Get("none.detail") : Menu.Note ?? "", faint: true, TextAnchor.MiddleCenter);
        look.Text(words, Column, Look.Height - Top - look.RowHeight, between, settings && state.Relay == "" ? Texts.Get("relay.unset") : remark, faint: true, TextAnchor.MiddleCenter);
        if (settings) look.Settings(list!);
        else look.Avatars(list!);
        look.Toggles(toggles!);
    }

    void Turn(bool toSettings)
    {
        settings = toSettings;
        list!.anchoredPosition = Vector2.zero;
        Refresh();
    }
}

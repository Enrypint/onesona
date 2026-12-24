using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>What a game does at the moment, as far as the menu, the wheel and the doll have to know.</summary>
public struct Moment
{
    /// <summary>The player walks around, and the mouse turns the camera.</summary>
    public bool Playing;
    /// <summary>One of the game's own menus is open, where a button for ours fits.</summary>
    public bool InMenu;
    /// <summary>Keys are letters now.</summary>
    public bool Typing;
    /// <summary>How the mouse moved, 1 being the way from the middle of the wheel to its edge.</summary>
    public Vector2 Mouse;
    /// <summary>Whom the doll copies, or null while the game hides its own displays or shows the player anyway.</summary>
    public Character? Player;
}

/// <summary>The avatar menu, the button that opens it, the toggle wheel and the doll. A game says when each may appear and how it looks.</summary>
public sealed class MenuWindow
{
    const float MinMargin = 60, MaxWidth = 1680, Column = 440, Top = 96, ListTop = 180, ListHeight = 716;
    const float PictureTop = 60, PictureHeight = 860, ButtonWidth = 280;

    readonly Look look;
    readonly Paint paint;
    readonly int stageLayer;
    readonly string remark;
    readonly Wheel wheel;
    readonly Doll doll;
    RectTransform? window, picture, words, list, toggles, opener;
    Preview? preview;
    bool settings, spinning;

    /// <summary>Called when the wheel opens and closes, during which the mouse should not turn the camera.</summary>
    public event Action<bool>? Spun;
    /// <summary>Called after the menu opened or closed, for example to free the mouse.</summary>
    public event Action<bool>? Shown;

    /// <summary><paramref name="stageLayer"/> is for <see cref="Preview"/>. <paramref name="corner"/> is where the doll stands in a game that
    /// leaves this corner free, and <paramref name="dollOn"/> whether it is there before the player chooses. <paramref name="remark"/> is
    /// something this game's players should know.</summary>
    public MenuWindow(Look look, Paint paint, int stageLayer, string corner, bool dollOn, string? remark = null)
    {
        Doll.AtFirst = (dollOn, corner);
        (this.look, this.paint, this.stageLayer, this.remark) = (look, paint, stageLayer, remark ?? "");
        wheel = new Wheel(look, paint, stageLayer);
        doll = new Doll(stageLayer);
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

    /// <summary>Call every frame, after the characters.</summary>
    public void Update(Moment now, KeyCode menuKey, KeyCode wheelKey, float seconds)
    {
        if (!now.Typing && Keys.Pressed(menuKey)) Show(!IsOpen);
        else if (IsOpen && Keys.Pressed(KeyCode.Escape)) Show(false);
        preview?.Drag(picture!, Keys.Pointer(), Keys.Click());
        preview?.Show(Engine.State.Avatar, seconds);
        Offer(now.InMenu && !IsOpen, menuKey);

        bool playing = now.Playing && !IsOpen;
        bool open = wheel.Update(playing && !now.Typing && Keys.Held(wheelKey), now.Mouse, seconds);
        if (open != spinning) Spun?.Invoke(spinning = open);
        doll.Update(playing ? now.Player : null, seconds);
    }

    void Offer(bool wanted, KeyCode key)
    {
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

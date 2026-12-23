using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>Draws the contents of a Sona menu: words on the game's background, solid marks for what is on and hollow ones for what is off.
/// A game derives from this and supplies its own panels, buttons and letters. Positions are in units of the canvas, from the upper left corner.</summary>
public abstract class Look
{
    /// <summary>Every layer is this high on every screen.</summary>
    public const float Height = 1080;
    /// <summary>How far a list reaches to the left of its words, for the bar next to the worn avatar.</summary>
    public const float Hang = 20;
    const float Dim = 0.55f, MarkSize = 16, Tall = 1.25f;

    public float RowHeight = 52, Gap = 6, TextSize = 24;

    float SmallSize => TextSize * 0.75f;
    float HeadingSize => TextSize * 1.4f;

    public static float Width => Height * Screen.width / Screen.height;

    /// <summary>The nearest whole number of pixels, but at least one.</summary>
    public static int Pixels(float length) => Mathf.Max(1, Mathf.RoundToInt(length * Screen.height / Height));

    /// <summary>The one colour in the menu.</summary>
    protected virtual Color Accent => Color.white;

    /// <summary>The background of a menu.</summary>
    protected abstract void Panel(RectTransform box);

    /// <summary>One of the game's buttons. <paramref name="chosen"/> is how the game marks a selected one.</summary>
    protected abstract Button Plate(RectTransform box, bool chosen);

    /// <summary>One line of text that ends with dots when it is too long.</summary>
    protected abstract void Write(RectTransform box, string text, float size, TextAnchor align, bool faint);

    /// <summary>A layer over the game's own menus, unless its <paramref name="order"/> is lower than theirs.</summary>
    public static RectTransform Layer(string name, int order = 30000)
    {
        var screen = new GameObject(name);
        Object.DontDestroyOnLoad(screen);
        var canvas = screen.AddComponent<Canvas>();
        canvas.renderMode = RenderMode.ScreenSpaceOverlay;
        canvas.sortingOrder = order;
        var scaler = screen.AddComponent<CanvasScaler>();
        scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize;
        scaler.referenceResolution = new Vector2(Height * 16 / 9, Height);
        scaler.matchWidthOrHeight = 1;
        screen.AddComponent<GraphicRaycaster>();
        return screen.GetComponent<RectTransform>();
    }

    public static RectTransform Box(Transform parent, float x, float y, float width, float height)
    {
        var box = new GameObject("Box").AddComponent<RectTransform>();
        box.SetParent(parent, false);
        box.anchorMin = box.anchorMax = box.pivot = Vector2.up;
        box.anchoredPosition = new Vector2(x, -y);
        box.sizeDelta = new Vector2(width, height);
        return box;
    }

    public static void Clear(Transform parent)
    {
        for (int i = parent.childCount - 1; i >= 0; i--) Object.Destroy(parent.GetChild(i).gameObject);
    }

    public RectTransform Window(Transform parent, float x, float y, float width, float height)
    {
        RectTransform box = Box(parent, x, y, width, height);
        Panel(box);
        return box;
    }

    /// <summary>A part of a window whose contents can be longer than itself; then a bar at its right edge shows where one is. Fill the returned box.</summary>
    public static RectTransform List(Transform parent, float x, float y, float width, float height)
    {
        RectTransform frame = Box(parent, x, y, width, height);
        frame.gameObject.AddComponent<RectMask2D>();
        RectTransform track = Box(frame, width - Hang, 0, Hang, height);
        Solid(track, Color.clear);
        RectTransform handle = Box(Box(track, Hang - Sharp(3), 0, Sharp(3), height), 0, 0, 0, 0);
        Solid(handle, new Color(1, 1, 1, Dim / 2));
        var bar = track.gameObject.AddComponent<Scrollbar>();
        bar.handleRect = handle;
        bar.direction = Scrollbar.Direction.BottomToTop;

        var scroll = frame.gameObject.AddComponent<ScrollRect>();
        scroll.content = Box(frame, 0, 0, width - Hang, height);
        scroll.viewport = frame;
        scroll.horizontal = false;
        scroll.movementType = ScrollRect.MovementType.Clamped;
        scroll.scrollSensitivity = 40;
        scroll.verticalScrollbar = bar;
        scroll.verticalScrollbarVisibility = ScrollRect.ScrollbarVisibility.AutoHide;
        return scroll.content;
    }

    public void Text(Transform parent, float x, float y, float width, string text, bool faint = false, TextAnchor align = TextAnchor.MiddleLeft) =>
        Write(Box(parent, x, y, width, RowHeight), text, faint ? SmallSize : TextSize, align, faint);

    /// <summary>Words that begin, end or have their middle at a place.</summary>
    public void Label(Transform parent, Vector2 place, string text, TextAnchor align, bool faint, float scale = 1)
    {
        const float width = 440;
        float left = align == TextAnchor.MiddleLeft ? 0 : align == TextAnchor.MiddleRight ? width : width / 2;
        Write(Box(parent, place.x - left, place.y - RowHeight / 2, width, RowHeight), text, TextSize * scale, align, faint);
    }

    public void Heading(Transform parent, float x, float y, float width, string text) =>
        Write(Box(parent, x, y, width, RowHeight), text, HeadingSize, TextAnchor.MiddleLeft, false);

    /// <summary>A heading that leads to another page. Returns where it ends.</summary>
    public float Tab(Transform parent, float x, string text, bool open, Action click)
    {
        RectTransform box = Box(parent, x, 0, 0, RowHeight), words = Box(box, 0, 0, 0, RowHeight);
        Write(words, text, HeadingSize, TextAnchor.MiddleLeft, false);
        box.sizeDelta = words.sizeDelta = new Vector2(LayoutUtility.GetPreferredWidth(words) + 1, RowHeight);
        Click(box, words, open, click);
        return x + box.sizeDelta.x;
    }

    public void Press(Transform parent, float x, float y, float width, string text, Action click, bool chosen = false)
    {
        RectTransform box = Box(parent, x, y, width, RowHeight);
        Plate(box, chosen).onClick.AddListener((UnityEngine.Events.UnityAction)(() => click()));
        Write(Box(box, 12, 0, width - 24, RowHeight), text, TextSize, TextAnchor.MiddleCenter, false);
    }

    /// <summary>Every avatar with its authors, a bar next to the worn one. Broken ones say why and cannot be chosen.</summary>
    public void Avatars(RectTransform list) => Fill(list, Menu.Avatars, RowHeight * Tall, (box, choice, width) =>
    {
        if (choice.Chosen) Solid(Box(box, 0, 14, Sharp(4), box.sizeDelta.y - 16), Accent);
        RectTransform name = Words(box, Hang, width, choice.Name, choice.Detail, !choice.Usable);
        if (choice.Usable) Click(box, name, choice.Chosen, choice.Choose);
    });

    public void Toggles(RectTransform list) => Fill(list, Menu.Toggles, RowHeight, (box, row, width) =>
    {
        Mark(box, Hang, row.On == true);
        Click(box, Words(box, Hang + MarkSize * 2, width, row.Label), row.On == true, () => row.Step());
    });

    /// <summary>Names on the left, values at the right edge. A click brings the next value.</summary>
    public void Settings(RectTransform list) => Fill(list, Menu.Settings, RowHeight * Tall, (box, row, width) =>
    {
        if (row.On is { } on) Mark(box, width - MarkSize, on);
        else Write(Box(box, Hang, 0, width - Hang, RowHeight), row.Value, TextSize, TextAnchor.MiddleRight, false);
        Click(box, Words(box, Hang, width, row.Label, row.Detail), false, () => row.Step());
    });

    static void Fill<T>(RectTransform list, IEnumerable<T> items, float height, Action<RectTransform, T, float> draw)
    {
        Clear(list);
        float width = list.sizeDelta.x, y = 0;
        foreach (T item in items.ToArray())
        {
            draw(Box(list, 0, y, width, height), item, width);
            y += height;
        }
        list.sizeDelta = new Vector2(width, y);
    }

    /// <summary>The line of a list from one place to another, with a smaller one below it. Returns the box of the first.</summary>
    RectTransform Words(RectTransform row, float left, float right, string text, string detail = "", bool faint = false)
    {
        RectTransform words = Box(row, left, 0, right - left, RowHeight);
        Write(words, text, TextSize, TextAnchor.MiddleLeft, faint);
        if (detail != "") Write(Box(row, left, RowHeight / 2, right - left, RowHeight), detail, SmallSize, TextAnchor.MiddleLeft, true);
        return words;
    }

    /// <summary>Makes a box react to clicks. Its words are dim until the mouse is on it, or always bright.</summary>
    static void Click(RectTransform box, RectTransform words, bool bright, Action click)
    {
        Solid(box, Color.clear);
        var button = box.gameObject.AddComponent<Button>();
        ColorBlock colors = button.colors;
        colors.normalColor = colors.selectedColor = new Color(1, 1, 1, bright ? 1 : Dim);
        colors.highlightedColor = colors.pressedColor = Color.white;
        colors.fadeDuration = 0;
        button.colors = colors;
        button.targetGraphic = words.GetComponent<Graphic>();
        button.onClick.AddListener((UnityEngine.Events.UnityAction)(() => click()));
    }

    /// <summary>A small square: solid means on, hollow means off.</summary>
    void Mark(RectTransform row, float x, bool on)
    {
        float size = Sharp(MarkSize), line = Sharp(1.5f), inner = size - line * 2;
        RectTransform box = Box(row, x, (RowHeight - size) / 2, size, size);
        if (on)
        {
            Solid(box, Color.white);
            return;
        }
        foreach ((float left, float top, float width, float height) in new[] { (0f, 0f, size, line), (0f, size - line, size, line), (0f, line, line, inner), (size - line, line, line, inner) })
        {
            Solid(Box(box, left, top, width, height), new Color(1, 1, 1, Dim));
        }
    }

    static void Solid(RectTransform box, Color color) => box.gameObject.AddComponent<Image>().color = color;

    /// <summary>A length that is a whole number of pixels, so that thin lines are all equally thick.</summary>
    static float Sharp(float length) => Pixels(length) * Height / Screen.height;
}

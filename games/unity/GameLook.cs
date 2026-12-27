using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
#if MELONLOADER
using Il2CppTMPro;
#else
using TMPro;
#endif

namespace Sona.Unity;

/// <summary>Looks like the game by copying one of its buttons and its letters. Every mod compiles this file itself, because mod loaders
/// disagree about the name of TextMeshPro.</summary>
sealed class GameLook : Look
{
    readonly Color background;
    readonly Color color = new(0.2f, 0.2f, 0.22f);
    readonly Sprite? shape;
    readonly Image.Type type;
    readonly ColorBlock? reaction;
    readonly TMP_FontAsset? font;

    /// <summary>Copies the first of <paramref name="buttons"/> that has a picture and letters. Without one, buttons are plain.</summary>
    public GameLook(IEnumerable<Button> buttons, Color background)
    {
        this.background = background;
        Button? sample = buttons.FirstOrDefault(button => button.GetComponent<Image>() != null && Words(button) != null);
        if (sample == null) return;
        Image image = sample.GetComponent<Image>();
        (shape, type, color, reaction) = (image.sprite, image.type, image.color, sample.colors);
        font = Words(sample)!.font;
        // A grey button has no colour to offer.
        (Color best, float strength) = new[] { color, sample.colors.normalColor, sample.colors.highlightedColor }.Select(one => (one, Saturation(one))).OrderBy(one => one.Item2).Last();
        if (strength > 0.3f) Accent = new Color(best.r, best.g, best.b) / best.maxColorComponent;
        // The look outlives the scene that it was found in.
        foreach (Object? asset in new Object?[] { shape, font })
        {
            if (asset != null) asset.hideFlags |= HideFlags.DontUnloadUnusedAsset;
        }
    }

    /// <summary>Some games leave out the method that looks for one component among the children, and what the mod loader puts in its place
    /// does not work. The one that looks for all of them is always there.</summary>
    static TextMeshProUGUI? Words(Button button) => button.GetComponentsInChildren<TextMeshProUGUI>(true).FirstOrDefault();

    protected override Color Accent { get; } = Color.white;

    static float Saturation(Color color) => 1 - Mathf.Min(color.r, Mathf.Min(color.g, color.b)) / Mathf.Max(color.maxColorComponent, 0.01f);

    protected override void Panel(RectTransform box) => box.gameObject.AddComponent<Image>().color = background;

    protected override Button Plate(RectTransform box, bool isChosen)
    {
        var image = box.gameObject.AddComponent<Image>();
        (image.sprite, image.type, image.color) = (shape, type, isChosen ? Accent : color);
        var button = box.gameObject.AddComponent<Button>();
        button.targetGraphic = image;
        if (reaction is { } colors) button.colors = colors;
        return button;
    }

    protected override void Write(RectTransform box, string text, float size, TextAnchor align, bool faint)
    {
        var words = box.gameObject.AddComponent<TextMeshProUGUI>();
        if (font != null) words.font = font;
        words.richText = false;
        words.text = text;
        words.fontSize = size;
        words.color = new Color(1, 1, 1, faint ? 0.55f : 1);
        words.alignment = align switch
        {
            TextAnchor.MiddleLeft => TextAlignmentOptions.Left,
            TextAnchor.MiddleRight => TextAlignmentOptions.Right,
            _ => TextAlignmentOptions.Center,
        };
#pragma warning disable CS0618 // Unity 6 has another name for this, too.
        words.enableWordWrapping = false;
#pragma warning restore CS0618
        words.overflowMode = TextOverflowModes.Ellipsis;
        words.raycastTarget = false;
    }
}

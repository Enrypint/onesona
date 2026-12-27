using System.Linq;
using Il2CppTMPro;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;

namespace Sona.Bonelab;

/// <summary>Looks like the game's panels by copying a button and the letters of one. The laser of the menu finds buttons by their colliders.</summary>
sealed class PanelLook : Look
{
    const int UiLayer = 5;
    const float ButtonDepth = 10;

    readonly Button? sample;
    readonly Image? plate;
    readonly TMP_FontAsset? font;

    public PanelLook(Component panel)
    {
        sample = panel.GetComponentsInChildren<Button>(true).FirstOrDefault(button => button.GetComponent<Image>() != null);
        plate = sample?.GetComponent<Image>();
        font = panel.GetComponentInChildren<TMP_Text>(true)?.font;
    }

    /// <summary>The game's own background stays behind the page.</summary>
    protected override void Panel(RectTransform box) { }

    protected override Button Plate(RectTransform box, bool chosen)
    {
        var image = box.gameObject.AddComponent<Image>();
        var button = box.gameObject.AddComponent<Button>();
        button.targetGraphic = image;
        if (plate != null)
        {
            (image.sprite, image.type, image.color) = (plate.sprite, plate.type, plate.color);
            ColorBlock colors = sample!.colors;
            if (chosen) colors.normalColor = colors.pressedColor;
            button.colors = colors;
        }
        var touch = box.gameObject.AddComponent<BoxCollider>();
        touch.isTrigger = true;
        touch.center = box.rect.center;
        touch.size = new Vector3(box.rect.width, box.rect.height, ButtonDepth);
        box.gameObject.layer = UiLayer;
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
        words.alignment = align == TextAnchor.MiddleLeft ? TextAlignmentOptions.Left : TextAlignmentOptions.Center;
        words.enableWordWrapping = false;
        // Long words get smaller before they are cut off.
        (words.enableAutoSizing, words.fontSizeMin, words.fontSizeMax) = (true, size * 0.6f, size);
        words.overflowMode = TextOverflowModes.Ellipsis;
        words.raycastTarget = false;
    }
}

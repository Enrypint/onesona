using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Sona.Unity;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace Sona.CasualtiesUnknown;

/// <summary>Puts the avatar into the pictures that the game shows instead of its world: the main menu, the loading screen and the endings. The
/// game draws its three characters there each in a pose of their own, and <c>poses.json</c> has an equal one for every picture.</summary>
static class Scenes
{
    /// <summary>One picture of the character on the screen, and the avatar that takes its place.</summary>
    sealed class Slot
    {
        readonly Image original;
        readonly Setting setting;
        readonly Portrait portrait;
        readonly RawImage picture;
        readonly RawImage? cargo;
        public readonly string Name;

        public Slot(Image original, string name, Texture? carried, Paint paint)
        {
            (this.original, Name, setting) = (original, name, Settings[name]);
            portrait = new Portrait(setting, paint);
            picture = Add("Sona Avatar");
            if (carried == null || setting.Cargo is not { } part) return;
            cargo = Add("Sona Cargo");
            cargo.texture = carried;
            cargo.uvRect = new Rect(part.x / carried.width, 1 - part.yMax / carried.height, part.width / carried.width, part.height / carried.height);
        }

        public bool IsFor(Image image, string name, Texture? carried) => original == image && Name == name && carried == (cargo == null ? null : cargo.texture);

        /// <summary>Under the mouse the game shows a line around its character. The avatar's own lines light up instead.</summary>
        public void Update(Image? line, float seconds)
        {
            float glow = line == null ? 0 : Mathf.InverseLerp(Hidden, 1, line.color.a);
            portrait.Draw(glow, seconds);
            bool isThere = portrait.Picture != null;
            picture.enabled = isThere;
            if (cargo != null) cargo.enabled = isThere;
            original.canvasRenderer.SetAlpha(isThere ? 0 : 1);
            if (!isThere) return;
            picture.texture = portrait.Picture;
            picture.color = original.color;
            Put(picture, portrait.Place);
            if (cargo != null) Put(cargo, setting.Cargo!.Value);
        }

        public void Remove()
        {
            portrait.Dispose();
            if (original != null) original.canvasRenderer.SetAlpha(1);
            foreach (RawImage? ours in new[] { picture, cargo })
            {
                if (ours != null) Object.Destroy(ours.gameObject);
            }
        }

        RawImage Add(string name)
        {
            var image = new GameObject(name).AddComponent<RawImage>();
            image.raycastTarget = false;
            image.rectTransform.SetParent(original.transform, false);
            image.rectTransform.SetSiblingIndex(cargo == null && picture == null ? 0 : 1);
            image.rectTransform.anchorMin = image.rectTransform.anchorMax = image.rectTransform.pivot = Vector2.up;
            return image;
        }

        /// <summary>The <paramref name="place"/> is in pixels of the original picture, which fills the whole image.</summary>
        void Put(RawImage image, Rect place)
        {
            Vector2 size = original.rectTransform.rect.size / original.sprite.rect.size;
            image.rectTransform.anchoredPosition = new Vector2(place.x, -place.y) * size;
            image.rectTransform.sizeDelta = place.size * size;
        }
    }

    /// <summary>How visible the game's line is while the mouse is somewhere else.</summary>
    const float Hidden = 0.03f;
    /// <summary>In seconds, between two looks for the menu.</summary>
    const float Patience = 0.5f;

    static readonly Dictionary<string, Setting> Settings = Read();
    static readonly List<Slot> Slots = new();
    static MenuExperimentBlink? menu;
    static float nextLook;

    static Scenes() => Sona.Unity.Engine.Stopped += Clear;

    public static void Update(Paint paint, float seconds)
    {
        if (menu == null && Time.unscaledTime > nextLook)
        {
            nextLook = Time.unscaledTime + Patience;
            menu = Object.FindObjectOfType<MenuExperimentBlink>();
        }
        var now = new List<(Image Image, string Name, Texture? Cargo, Image? Line)>();
        if (menu != null && menu.isActiveAndEnabled)
        {
            string line = menu.outline.sprite == null ? "" : menu.outline.sprite.name;
            now.Add((menu.GetComponent<Image>(), "menu" + (line.StartsWith("milky", StringComparison.Ordinal) ? 1 : line.StartsWith("dune", StringComparison.Ordinal) ? 2 : 0), null, menu.outline));
            // The game lights the eye of its character, which is somewhere else now.
            Hide(menu.outline);
            Hide(menu.shine);
        }
        WorldGeneration world = WorldGeneration.world;
        if (world != null)
        {
            Body? body = PlayerCamera.main == null ? null : PlayerCamera.main.body;
            Image sitting = world.genRects[2].GetComponent<Image>();
            if (body != null && sitting.isActiveAndEnabled) now.Add((sitting, "load" + body.charType, null, null));
            // First come those of the three who carry something, then the same without it.
            Image over = world.cutsceneOver;
            int which = over.isActiveAndEnabled ? Array.IndexOf(world.cutsceneImages, over.sprite) : -1;
            if (which is >= 0 and < 6) now.Add((over, "end" + which % 3, which < 3 ? over.sprite.texture : null, null));
        }

        foreach (Slot slot in Slots.Where(slot => !now.Any(one => slot.IsFor(one.Image, one.Name, one.Cargo))).ToList())
        {
            slot.Remove();
            Slots.Remove(slot);
        }
        foreach (var (image, name, cargo, line) in now)
        {
            if (Sona.Unity.Engine.State.Avatar == "" || !Settings.ContainsKey(name)) continue;
            Slot? slot = Slots.Find(slot => slot.IsFor(image, name, cargo));
            if (slot == null) Slots.Add(slot = new Slot(image, name, cargo, paint));
            slot.Update(line, seconds);
        }
    }

    static void Hide(Image image)
    {
        if (image != null) image.canvasRenderer.SetAlpha(Slots.Count > 0 && Sona.Unity.Engine.State.Avatar != "" ? 0 : 1);
    }

    static void Clear()
    {
        foreach (Slot slot in Slots) slot.Remove();
        Slots.Clear();
        if (menu == null) return;
        menu.outline.canvasRenderer.SetAlpha(1);
        menu.shine.canvasRenderer.SetAlpha(1);
    }

    static Dictionary<string, Setting> Read()
    {
        using Stream file = typeof(Scenes).Assembly.GetManifestResourceStream("poses")!;
        using var text = new StreamReader(file, Encoding.UTF8);
        return Setting.Read(text.ReadToEnd());
    }
}

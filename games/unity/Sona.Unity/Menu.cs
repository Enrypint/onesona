using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

namespace Sona.Unity;

/// <summary>What a Sona menu contains. Every game draws it with its own widgets, and draws it again on <see cref="Engine.Changed"/>.</summary>
public static class Menu
{
    /// <summary>One avatar to choose.</summary>
    public sealed class Choice
    {
        public readonly string Id, Name, Detail;
        public readonly bool Chosen, Usable;

        internal Choice(string id, string name, string detail, bool usable)
        {
            (Id, Name, Detail, Usable) = (id, name, detail, usable);
            Chosen = Engine.State.Avatar == id;
        }

        public void Choose() => Engine.Set("avatar", Id);
    }

    /// <summary>One line with a value: a switch when <see cref="On"/> is set, else something to step through.</summary>
    public sealed class Row
    {
        public readonly string Label, Value;
        /// <summary>A smaller second line, or empty. A row with one does not step, it has a single action.</summary>
        public string Detail { get; internal set; } = "";
        public readonly bool? On;
        readonly Action<int> step;

        internal Row(string label, string value, Action<int> step) => (Label, Value, this.step) = (label, value, step);

        internal Row(string label, bool on, Action<bool> set)
            : this(label, Texts.Get(on ? "on" : "off"), _ => set(!on)) => On = on;

        /// <summary><paramref name="direction"/> is 1 or -1.</summary>
        public void Step(int direction = 1) => step(direction);
    }

    static readonly string[] Heights = { "own", "game" };
    static readonly int[] TextureSizes = { 512, 1024, 2048, 4096 };

    /// <summary>The game's own character comes first.</summary>
    public static IEnumerable<Choice> Avatars =>
        Engine.State.Avatars
            .Select(avatar => new Choice(avatar.Id, avatar.Name, avatar.Error ?? avatar.Authors, avatar.Error == null))
            .Prepend(new Choice("", Texts.Get("none"), Texts.Get("none.detail"), true));

    public static IEnumerable<Row> Toggles =>
        Engine.State.Toggles.Select(toggle => new Row(toggle.Name, toggle.On, on => Engine.Set(toggle, on)));

    public static IEnumerable<Row> Settings
    {
        get
        {
            State state = Engine.State;
            yield return new Row(Texts.Get("height"), Texts.Get("height." + state.Height), Pick(Heights, state.Height, "height"));
            foreach (Row row in Doll.Settings) yield return row;
            int volume = Mathf.RoundToInt(state.Volume * 5);
            yield return new Row(Texts.Get("volume"), $"{volume * 20}%", by => Engine.Set("volume", (volume + by + 6) % 6 / 5f));
            yield return new Row(Texts.Get("textures"), $"{state.MaxTexture} px", Pick(TextureSizes, state.MaxTexture, "maxTexture"));
            yield return new Row(Texts.Get("others"), state.ShowOthers, on => Engine.Set("showOthers", on));
            yield return new Row(Texts.Get("relay"), Texts.Get("relay." + (state.Relay == "" ? "none" : state.Network)), _ => Engine.Set("relay", Pasted() == state.Relay ? "" : Pasted()))
            {
                Detail = state.Relay == "" ? Texts.Get("relay.paste") : state.Relay,
            };
        }
    }

    /// <summary>What to say about the worn avatar, or null when all is well.</summary>
    public static string? Note => Engine.State.Wearing switch
    {
        "loading" => Texts.Get("loading"),
        "failed" => Engine.State.Problem,
        _ => null,
    };

    public static string RelayStatus => Texts.Get("relay." + (Engine.State.Relay == "" ? "unset" : Engine.State.Network));

    public static void OpenFolder() => Application.OpenURL(new Uri(Engine.State.Folder).AbsoluteUri);

    /// <summary>The address in the clipboard, or nothing. Players get it from a friend, and typing it would need a text field that each game
    /// treats differently. Pasting the same address again turns the relay off.</summary>
    static string Pasted()
    {
        string text = GUIUtility.systemCopyBuffer.Trim();
        return Uri.TryCreate(text, UriKind.Absolute, out _) ? text : "";
    }

    static Action<int> Pick<T>(T[] values, T now, string setting) where T : notnull =>
        by => Engine.Set(setting, Next(values, now, by));

    internal static T Next<T>(T[] values, T now, int by) => values[(Array.IndexOf(values, now) + by + values.Length) % values.Length];
}

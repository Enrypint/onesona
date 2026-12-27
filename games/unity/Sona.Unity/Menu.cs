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
        public readonly string Label, Value, Detail;
        public readonly bool? On;
        readonly Action<int> step;

        public Row(string label, string value, Action<int> step, string detail = "") => (Label, Value, this.step, Detail) = (label, value, step, detail);

        public Row(string label, bool on, Action<bool> set, string detail = "")
            : this(label, Texts.Get(on ? "on" : "off"), _ => set(!on), detail) => On = on;

        /// <summary><paramref name="direction"/> is 1 or -1.</summary>
        public void Step(int direction = 1) => step(direction);
    }

    /// <summary>Set by a game that tells how loud its players speak. The microphone is not needed there.</summary>
    public static bool HasVoices;
    /// <summary>Set by a game whose bodies hold the joints of avatars, so that avatars have no size of their own.</summary>
    public static bool FollowsBodies;

    /// <summary>Set by a game without other players.</summary>
    public static bool IsAlone;

    /// <summary>Set by a game that has settings of its own.</summary>
    public static Func<IEnumerable<Row>>? More;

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
            if (!FollowsBodies)
            {
                yield return new Row(Texts.Get("height"), Texts.Get("height." + state.Height), Pick(Heights, state.Height, "height"));
                yield return Share("size", state.Size, Engine.SetBody, 50, 200, 10);
            }
            yield return Share("head", state.Head, Engine.SetBody, 50, 200, 10);
            yield return Share("swing", state.Swing, Engine.SetBody, 0, 100, 20);
            foreach (Row row in Doll.Settings) yield return row;
            foreach (Row row in More?.Invoke() ?? Enumerable.Empty<Row>()) yield return row;
            yield return Share("volume", state.Volume, (setting, value) => Engine.Set(setting, value), 0, 100, 20);
            yield return new Row(Texts.Get("textures"), $"{state.MaxTexture} px", Pick(TextureSizes, state.MaxTexture, "maxTexture"));
            if (!IsAlone)
            {
                yield return new Row(Texts.Get("others"), state.ShowOthers, on => Engine.Set("showOthers", on));
                yield return new Row(Texts.Get("online"), state.Online, on => Engine.Set("online", on), Audience);
            }
            if (!HasVoices) yield return new Row(Texts.Get("microphone"), state.Microphone, on => Engine.Set("microphone", on), state.Deaf ? Texts.Get("microphone.none") : "");
        }
    }

    /// <summary>What to say about the worn avatar, or null when all is well.</summary>
    public static string? Note => Engine.State.Wearing switch
    {
        "loading" => Texts.Get("loading"),
        "failed" => Engine.State.Problem,
        _ => null,
    };

    /// <summary>Who sees the avatar. Without a session there is no connection, and none is missing.</summary>
    public static string Audience
    {
        get
        {
            State state = Engine.State;
            bool shown = state.Audience is "everybody" or "friends", connected = !Engine.Joined || state.Network == "online";
            return Texts.Get(shown && !connected ? "network." + state.Network : "audience." + state.Audience);
        }
    }

    public static void OpenFolder() => Application.OpenURL(new Uri(Engine.State.Folder).AbsoluteUri);

    /// <summary>A setting that the engine counts from 0 to 1, in percent. After the last value comes the first.</summary>
    static Row Share(string setting, float value, Action<string, float> set, int least, int most, int step)
    {
        int count = (most - least) / step + 1, now = Mathf.Clamp(Mathf.RoundToInt((value * 100 - least) / step), 0, count - 1);
        return new Row(Texts.Get(setting), $"{Mathf.RoundToInt(value * 100)}%", by => set(setting, (least + (now + by + count) % count * step) / 100f));
    }

    static Action<int> Pick<T>(T[] values, T now, string setting) where T : notnull =>
        by => Engine.Set(setting, Next(values, now, by));

    public static T Next<T>(T[] values, T now, int by) => values[(Array.IndexOf(values, now) + by + values.Length) % values.Length];
}

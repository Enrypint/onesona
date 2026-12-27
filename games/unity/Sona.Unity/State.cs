using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;

namespace Sona.Unity;

/// <summary>What the engine reports about avatars, settings and the network.</summary>
public sealed class State
{
    public readonly string Folder;
    public readonly IReadOnlyList<AvatarInfo> Avatars;
    /// <summary>Null without an avatar, else "loading", "ready" or "failed".</summary>
    public readonly string? Wearing;
    public readonly string? Problem;
    public readonly IReadOnlyList<Toggle> Toggles;
    /// <summary>What the wheel offers, for a game with a menu of its own for that.</summary>
    public readonly IReadOnlyList<Entry> Wheel;
    /// <summary>"offline", "connecting", "online" or "taken".</summary>
    public readonly string Network;
    /// <summary>Who sees the avatar: "everybody", "friends", "nobody", or "private" for one that stays on this computer.</summary>
    public readonly string Audience;
    /// <summary>The player wants the microphone to move the mouth, but there is none.</summary>
    public readonly bool Deaf;

    public readonly string Avatar;
    /// <summary>"own" keeps the avatar's height, "game" fits it to the game's character.</summary>
    public readonly string Height;
    /// <summary>What the player changed about the worn avatar, see <see cref="Engine.SetBody"/>. 1 is as the author made it.</summary>
    public readonly float Size, Head, Swing;
    public readonly float Volume;
    public readonly int MaxTexture;
    public readonly bool ShowOthers;
    public readonly bool Microphone;
    /// <summary>Whether other players may see the avatar, and the other way round.</summary>
    public readonly bool Online;
    readonly Dictionary<string, object?>? options;

    internal State(string json, string game)
    {
        var state = Json.Parse(json);
        var settings = (Dictionary<string, object?>)state["settings"]!;
        var wearing = state["wearing"] as Dictionary<string, object?>;
        Folder = (string)state["folder"]!;
        Network = (string)state["network"]!;
        Audience = (string)state["audience"]!;
        Deaf = (bool)state["deaf"]!;
        Avatars = Objects(state["avatars"]).Select(avatar => new AvatarInfo(avatar)).ToArray();
        Wearing = wearing?["status"] as string;
        Problem = wearing != null && wearing.TryGetValue("reason", out object? reason) ? reason as string : null;
        Toggles = wearing != null && wearing.TryGetValue("toggles", out object? toggles)
            ? Objects(toggles).Select(toggle => new Toggle((string)toggle["name"]!, (bool)toggle["on"]!)).ToArray()
            : new Toggle[0];
        Wheel = Entry.List(wearing, "wheel");
        Avatar = (string)settings["avatar"]!;
        Height = (string)settings["height"]!;
        var body = (Dictionary<string, object?>)state["body"]!;
        Size = (float)(double)body["size"]!;
        Head = (float)(double)body["head"]!;
        Swing = (float)(double)body["swing"]!;
        Volume = (float)(double)settings["volume"]!;
        MaxTexture = (int)(double)settings["maxTexture"]!;
        ShowOthers = (bool)settings["showOthers"]!;
        Microphone = (bool)settings["microphone"]!;
        Online = (bool)settings["online"]!;
        options = ((Dictionary<string, object?>)settings["games"]!).TryGetValue(game, out object? own) ? own as Dictionary<string, object?> : null;
    }

    /// <summary>A setting that only this game has, see <see cref="Engine.SetOption"/>. It can be a string, a number or a boolean.</summary>
    public T Option<T>(string name, T otherwise) where T : notnull => Read(options, name, otherwise);

    /// <summary>The same for a setting of the worn avatar, see <see cref="Engine.SetOptionOfAvatar"/>.</summary>
    public T OptionOfAvatar<T>(string name, T otherwise) where T : notnull =>
        options != null && options.TryGetValue(name, out object? avatars) ? Read(avatars as Dictionary<string, object?>, Avatar, otherwise) : otherwise;

    static T Read<T>(Dictionary<string, object?>? from, string name, T otherwise) where T : notnull =>
        from != null && from.TryGetValue(name, out object? value) && value != null ? (T)Convert.ChangeType(value, typeof(T), CultureInfo.InvariantCulture) : otherwise;

    internal static IEnumerable<Dictionary<string, object?>> Objects(object? list) => ((List<object?>)list!).Cast<Dictionary<string, object?>>();
}

public sealed class AvatarInfo
{
    public readonly string Id;
    public readonly string Name;
    public readonly string Authors;
    /// <summary>Why the avatar cannot be used, or null.</summary>
    public readonly string? Error;

    internal AvatarInfo(Dictionary<string, object?> avatar)
    {
        Id = (string)avatar["id"]!;
        Name = (string)avatar["name"]!;
        Authors = string.Join(", ", (List<object?>)avatar["authors"]!);
        Error = avatar["error"] as string;
    }
}

public sealed class Toggle
{
    public readonly string Name;
    public readonly bool On;

    internal Toggle(string name, bool on) => (Name, On) = (name, on);
}

/// <summary>A place on the wheel. Its kind is "toggle", "reaction", "group", "reactions", "back" or "more".</summary>
public sealed class Entry
{
    readonly string? name;

    public readonly string Kind;
    public readonly bool On;
    /// <summary>What a group and the reactions lead to.</summary>
    public readonly IReadOnlyList<Entry> Entries;

    internal Entry(Dictionary<string, object?> entry)
    {
        Kind = (string)entry["kind"]!;
        name = entry.TryGetValue("name", out object? words) ? (string)words! : null;
        On = entry.TryGetValue("on", out object? on) && (bool)on!;
        Entries = List(entry, "entries");
    }

    public string Name => name ?? Texts.Get(Kind);
    public string Label => Kind is "group" or "reactions" ? Name + " >" : Name;

    internal static Entry[] List(Dictionary<string, object?>? from, string field) =>
        from != null && from.TryGetValue(field, out object? entries) ? State.Objects(entries).Select(entry => new Entry(entry)).ToArray() : new Entry[0];
}

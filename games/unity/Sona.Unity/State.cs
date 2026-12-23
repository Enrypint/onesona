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
    /// <summary>"offline", "connecting" or "online".</summary>
    public readonly string Network;

    public readonly string Avatar;
    /// <summary>"own" keeps the avatar's height, "game" fits it to the game's character.</summary>
    public readonly string Height;
    public readonly float Volume;
    public readonly int MaxTexture;
    public readonly bool ShowOthers;
    public readonly string Relay;
    readonly Dictionary<string, object?>? options;

    internal State(string json, string game)
    {
        var state = Json.Parse(json);
        var settings = (Dictionary<string, object?>)state["settings"]!;
        var wearing = state["wearing"] as Dictionary<string, object?>;
        Folder = (string)state["folder"]!;
        Network = (string)state["network"]!;
        Avatars = Objects(state["avatars"]).Select(avatar => new AvatarInfo(avatar)).ToArray();
        Wearing = wearing?["status"] as string;
        Problem = wearing != null && wearing.TryGetValue("reason", out object? reason) ? reason as string : null;
        Toggles = wearing != null && wearing.TryGetValue("toggles", out object? toggles)
            ? Objects(toggles).Select(toggle => new Toggle((string)toggle["name"]!, (bool)toggle["on"]!)).ToArray()
            : new Toggle[0];
        Avatar = (string)settings["avatar"]!;
        Height = (string)settings["height"]!;
        Volume = (float)(double)settings["volume"]!;
        MaxTexture = (int)(double)settings["maxTexture"]!;
        ShowOthers = (bool)settings["showOthers"]!;
        Relay = (string)settings["relay"]!;
        options = ((Dictionary<string, object?>)settings["games"]!).TryGetValue(game, out object? own) ? own as Dictionary<string, object?> : null;
    }

    /// <summary>A setting that only this game has, see <see cref="Engine.SetOption"/>. It can be a string, a number or a boolean.</summary>
    public T Option<T>(string name, T otherwise) where T : notnull =>
        options != null && options.TryGetValue(name, out object? value) && value != null ? (T)Convert.ChangeType(value, typeof(T), CultureInfo.InvariantCulture) : otherwise;

    static IEnumerable<Dictionary<string, object?>> Objects(object? list) => ((List<object?>)list!).Cast<Dictionary<string, object?>>();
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

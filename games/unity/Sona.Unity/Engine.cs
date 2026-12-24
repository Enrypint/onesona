using System;
using System.IO;
using System.Runtime.InteropServices;
using UnityEngine;

namespace Sona.Unity;

/// <summary>Starts the engine, runs it once per frame and keeps the settings. Without it the game goes on as normal.</summary>
public static unsafe class Engine
{
    static Action<string> log = _ => { };
    static string game = "";
    static uint revision;
    static string? online;

    public static bool Running { get; private set; }
    public static State State { get; private set; } = null!;
    /// <summary>Called when <see cref="State"/> has news.</summary>
    public static event Action? Changed;
    /// <summary>Called when nothing will be updated any more, also after an error.</summary>
    public static event Action? Stopped;

    /// <summary>Loads <c>sona_native.dll</c>, which lies next to this assembly. <paramref name="game"/> is a name such as "megabonk".</summary>
    public static bool Start(string game, Action<string> log)
    {
        (Engine.game, Engine.log) = (game, log);
        string library = Path.Combine(Path.GetDirectoryName(typeof(Engine).Assembly.Location)!, "sona_native.dll");
        if (Native.LoadLibraryW(library) == IntPtr.Zero)
        {
            log($"Sona is off: {library} could not be loaded (error {Marshal.GetLastWin32Error()})");
        }
        else if (Native.sona_version() != Native.Version || !Native.sona_start(game, IntPtr.Zero))
        {
            log("Sona is off: its library is of another version or cannot write to its folder");
        }
        else
        {
            Refresh(Native.sona_tick());
            Running = true;
        }
        return Running;
    }

    /// <summary>Call once per frame, after the game's animation. <paramref name="update"/> updates the characters. An error in it
    /// switches Sona off and brings the game's own characters back.</summary>
    public static void Frame(Action update)
    {
        if (!Running) return;
        try
        {
            uint now = Native.sona_tick();
            if (now != revision) Refresh(now);
            update();
            Camera camera = Camera.main;
            if (camera != null)
            {
                Matrix4x4 place = camera.transform.localToWorldMatrix;
                Native.sona_listen(&place);
            }
        }
        catch (Exception error)
        {
            log($"Sona is off after an error: {error}");
            Stop();
        }
    }

    public static void Stop()
    {
        if (!Running) return;
        Running = false;
        Character.RemoveAll();
        Native.sona_stop();
        Stopped?.Invoke();
    }

    /// <summary>Changes one of the settings in <see cref="State"/>, by its name in <c>settings.json</c>.</summary>
    public static void Set(string setting, object value) => Native.sona_set($"{{\"{setting}\":{Json.Write(value)}}}");

    /// <summary>Stores a setting that only this game has. Read it with <see cref="State.Option{T}"/>.</summary>
    public static void SetOption(string name, object value) => Native.sona_set($"{{\"games\":{{\"{game}\":{{\"{name}\":{Json.Write(value)}}}}}}}");

    public static void Set(Toggle toggle, bool on) => Native.sona_toggle(toggle.Name, on);

    /// <summary>Call every frame with who is playing, or null outside of a session. Other computers call this player the same in
    /// <see cref="Character.Player"/>, for example by Steam id.</summary>
    public static void Online(string? me)
    {
        if (me == online) return;
        if (online != null) Native.sona_leave();
        if (me != null) Native.sona_join(me);
        online = me;
    }

    static void Refresh(uint now)
    {
        revision = now;
        State = new State(Marshal.PtrToStringUTF8(Native.sona_state())!, game);
        Changed?.Invoke();
    }
}

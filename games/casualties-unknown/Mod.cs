using System.Collections.Generic;
using BepInEx;
using HarmonyLib;
using Sona.Unity;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

namespace Sona.CasualtiesUnknown;

/// <summary>Where BepInEx starts Sona, and what it has to know about the game's screen.</summary>
[BepInPlugin("dev.sona.casualtiesunknown", "Sona", "0.1.0")]
public sealed class Mod : GameMod
{
    /// <summary>A layer without a name.</summary>
    const int StageLayer = 31;
    static readonly Color Background = new(0.07f, 0.07f, 0.09f);
    /// <summary>What players can go on doing while they look at the wheel.</summary>
    static readonly HashSet<string> Walking = new() { "left", "right", "up", "down", "jump" };
    static readonly string[] Sizes = { "fine", "game", "none" };

    static bool held, spinning;
    /// <summary>The frame in which the menu or the wheel closed.</summary>
    static int closed;

    Wearer? wearer;
    Paint? paint;

    protected override string Game => "casualties-unknown";

    /// <summary>The player has a pointer all the time.</summary>
    protected override bool HasPointer => true;

    /// <summary>How many pixels an avatar has to a unit of the game, whose own characters have 8. With 0 there are none to see.</summary>
    static int Pixels => Sona.Unity.Engine.State.Option("pixels", Sizes[0]) switch { "game" => 8, "none" => 0, _ => 16 };

    protected override void UpdatePeople(float seconds)
    {
        if (!Cutout.Works) return;
        paint ??= Paint.Flat();
        Scenes.Update(paint, Time.unscaledDeltaTime);
        Body? body = PlayerCamera.main == null ? null : PlayerCamera.main.body;
        if (wearer != null && wearer.Body != body)
        {
            wearer.Dispose();
            wearer = null;
        }
        if (body == null) return;
        wearer ??= new Wearer(body, paint);
        wearer.Update(Pixels, seconds);
    }

    protected override MenuWindow? MakeMenu()
    {
        Button[] buttons = FindObjectsOfType<Button>();
        if (paint == null || buttons.Length == 0) return null;
        Menu.FollowsBodies = Menu.IsAlone = true;
        Menu.More = () => new[]
        {
            new Menu.Row(Texts.Pick("Pixels", "Пиксели"), Texts.Pick(Name(false), Name(true)), by => Sona.Unity.Engine.SetOption("pixels", Menu.Next(Sizes, Sona.Unity.Engine.State.Option("pixels", Sizes[0]), by))),
        };
        var menu = new MenuWindow(new GameLook(buttons, Background) { TextSize = 20 }, paint, StageLayer, "topLeft", dollOn: false);
        // Players see themselves here, and a body in space would not look like it belongs.
        Doll.AtFirst = null;
        return menu;
    }

    static string Name(bool russian) => Pixels switch
    {
        8 => russian ? "как в игре" : "As in the game",
        0 => russian ? "нет" : "None",
        _ => russian ? "мелкие" : "Fine",
    };

    protected override Moment Look()
    {
        bool inWorld = PlayerCamera.main != null && PlayerCamera.main.body != null, paused = PauseHandler.main != null && PauseHandler.main.isPaused;
        GameObject? chosen = EventSystem.current == null ? null : EventSystem.current.currentSelectedGameObject;
        return new Moment
        {
            Playing = inWorld && !paused,
            InMenu = !inWorld || paused,
            Typing = (ConsoleScript.instance != null && ConsoleScript.instance.active) || (chosen != null && chosen.GetComponentInParent<TMP_InputField>() != null),
        };
    }

    protected override void Hold(bool held)
    {
        if (held != Mod.held) (Mod.held, closed) = (held, Time.frameCount);
    }

    protected override void HoldMouse(bool held) => (spinning, closed) = (held, Time.frameCount);

    /// <summary>The game asks here for the key of everything that a player can do. The key that closed something of ours must not pause it.</summary>
    [HarmonyPatch(typeof(KeyBinds), nameof(KeyBinds.GetBind))]
    static class Acting
    {
        static bool Prefix(string action, ref KeyCode __result)
        {
            bool free = !held && (!spinning || Walking.Contains(action)) && (action != "pause" || Time.frameCount > closed + 1);
            if (!free) __result = KeyCode.None;
            return free;
        }
    }

    [HarmonyPatch(typeof(Body), nameof(Body.Attack))]
    static class Attacking
    {
        static void Postfix(Body __instance, bool __result)
        {
            if (__result) Wearer.Attacked(__instance);
        }
    }
}

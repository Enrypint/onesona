using System;
using System.Linq;
using BepInEx;
using BepInEx.Configuration;
using HarmonyLib;
using UnityEngine;
#if !OLD_INPUT
using UnityEngine.InputSystem;
#endif
using UnityEngine.LowLevel;
using UnityEngine.PlayerLoop;

namespace Sona.Unity;

/// <summary>Where BepInEx 5 starts Sona in a game that runs on Mono, and what those games have in common. Every such mod compiles this file
/// itself, because the shared library knows nothing about mod loaders.</summary>
public abstract class GameMod : BaseUnityPlugin
{
    ConfigEntry<KeyCode> menuKey = null!, wheelKey = null!;
    MenuWindow? menu;

    /// <summary>The name of the game in Sona's settings.</summary>
    protected abstract string Game { get; }

    /// <summary>What a pixel of the mouse is on the wheel, whose edge is at 1.</summary>
    protected virtual float MouseSpeed => 0.01f;

    /// <summary>Called every frame after the game has animated everybody.</summary>
    protected abstract void UpdatePeople(float seconds);

    /// <summary>Returns null until the game has what the menu copies.</summary>
    protected abstract MenuWindow? MakeMenu();

    /// <summary>What the game does right now. The mouse and the keys are taken care of.</summary>
    protected abstract Moment Look();

    /// <summary>Called every frame while the menu is open during play, and once with false afterwards.</summary>
    protected abstract void Hold(bool held);

    void Awake()
    {
        menuKey = Config.Bind("Keys", "Menu", KeyCode.F7);
        wheelKey = Config.Bind("Keys", "Wheel", KeyCode.Z);
        Texts.Russian = Application.systemLanguage == SystemLanguage.Russian;
        IInputSystem input = UnityInput.Current;
        (Keys.Pressed, Keys.Held, Keys.Click) = (input.GetKeyDown, input.GetKey, () => input.GetMouseButton(0));
        (Keys.Pointer, Keys.Scroll) = (() => input.mousePosition, () => input.mouseScrollDelta.y);
        if (!Engine.Start(Game, Logger.LogInfo)) return;
        new Harmony(Info.Metadata.GUID).PatchAll(GetType().Assembly);
        Action frame = Frame;
        AfterEveryLateUpdate(() => Engine.Frame(frame));
        Application.quitting += Engine.Stop;
    }

    void Frame()
    {
        float seconds = Time.unscaledDeltaTime;
        UpdatePeople(Time.deltaTime);
        menu ??= MakeMenu();
        if (menu == null) return;
        Moment now = Look();
        now.Mouse = MouseMove() * MouseSpeed;
        bool open = menu.IsOpen;
        menu.Update(now, menuKey.Value, wheelKey.Value, seconds);
        if (menu.IsOpen || open) Hold(menu.IsOpen);
        if (!menu.IsOpen) return;
        Cursor.lockState = CursorLockMode.None;
        Cursor.visible = true;
    }

    /// <summary>In pixels.</summary>
    static Vector2 MouseMove() =>
#if OLD_INPUT
        new Vector2(Input.GetAxisRaw("Mouse X"), Input.GetAxisRaw("Mouse Y")) * 20;
#else
        Mouse.current == null ? Vector2.zero : Mouse.current.delta.ReadValue();
#endif

    /// <summary>A LateUpdate of our own could run before the game's, which move cameras, arms and what hands hold.</summary>
    static void AfterEveryLateUpdate(Action action)
    {
        PlayerLoopSystem loop = PlayerLoop.GetCurrentPlayerLoop();
        int late = Array.FindIndex(loop.subSystemList, phase => phase.type == typeof(PreLateUpdate));
        loop.subSystemList[late].subSystemList = loop.subSystemList[late].subSystemList.Append(new PlayerLoopSystem { type = typeof(GameMod), updateDelegate = () => action() }).ToArray();
        PlayerLoop.SetPlayerLoop(loop);
    }
}

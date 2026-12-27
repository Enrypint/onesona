using System;
#if !OLD_INPUT
using System.Collections.Generic;
#endif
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

#if OLD_INPUT
    /// <summary>The sensitivity of "Mouse X" and "Mouse Y" in the game. This is Unity's own.</summary>
    protected virtual float MouseSpeed => 0.1f;
#endif

    /// <summary>Called every frame after the game has animated everybody.</summary>
    protected abstract void UpdatePeople(float seconds);

    /// <summary>Returns null until the game has what the menu copies.</summary>
    protected abstract MenuWindow? MakeMenu();

    /// <summary>What the game does right now. The mouse and the keys are taken care of.</summary>
    protected abstract Moment Look();

    /// <summary>Called every frame while the menu is open during play, and once with false afterwards.</summary>
    protected abstract void Hold(bool held);

    /// <summary>For a game that draws a pointer of its own once <see cref="Hold"/> asks for it.</summary>
    protected virtual bool HasPointer => false;

#if OLD_INPUT
    /// <summary>Called when the wheel opens and closes. Meanwhile the game must not get the mouse, nor Escape, which closes the wheel.</summary>
    protected abstract void HoldMouse(bool held);
#else
    /// <summary>What the game would do with the mouse or with Escape, which closes the wheel.</summary>
    List<InputAction> stopped = new();

    /// <summary>Called when the wheel opens and closes. Meanwhile the game must not get the mouse, but the player can go on walking.</summary>
    protected virtual void HoldMouse(bool held)
    {
        if (held) stopped = InputSystem.ListEnabledActions().Where(action => action.controls.Any(control => control.device is Mouse || control == Keyboard.current?.escapeKey)).ToList();
        foreach (InputAction action in stopped)
        {
            if (held) action.Disable();
            else action.Enable();
        }
    }
#endif

    void Awake()
    {
        menuKey = Config.Bind("Keys", "Menu", KeyCode.F7);
        wheelKey = Config.Bind("Keys", "Wheel", KeyCode.Z);
        Texts.Russian = Application.systemLanguage == SystemLanguage.Russian;
        IInputSystem input = UnityInput.Current;
        (Keys.Pressed, Keys.Held, Keys.Click) = (input.GetKeyDown, input.GetKey, input.GetMouseButton);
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
        if (menu == null)
        {
            menu = MakeMenu();
            if (menu == null) return;
            menu.Spun += HoldMouse;
            menu.Shown += open =>
            {
                if (!open) Hold(false);
            };
        }
        Moment now = Look();
        now.Mouse = MouseMove();
        menu.Update(now, menuKey.Value, wheelKey.Value, seconds);
        if (!menu.IsOpen) return;
        Hold(true);
        if (HasPointer) return;
        Cursor.lockState = CursorLockMode.None;
        Cursor.visible = true;
    }

    /// <summary>In pixels. The old input counts each as half the sensitivity.</summary>
#if OLD_INPUT
    Vector2 MouseMove() => new Vector2(Input.GetAxisRaw("Mouse X"), Input.GetAxisRaw("Mouse Y")) * 2 / MouseSpeed;
#else
    static Vector2 MouseMove() => Mouse.current == null ? Vector2.zero : Mouse.current.delta.ReadValue();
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

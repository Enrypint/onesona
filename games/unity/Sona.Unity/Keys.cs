using System;
using UnityEngine;

namespace Sona.Unity;

/// <summary>The keyboard and the mouse. In games that only use Unity's newer input the old one throws. Their mods put something else here.</summary>
public static class Keys
{
    public static Func<KeyCode, bool> Pressed = Input.GetKeyDown, Held = Input.GetKey;
    /// <summary>Whether a button of the mouse is down: 0 for the left one, 1 for the right one.</summary>
    public static Func<int, bool> Click = Input.GetMouseButton;
    public static Func<Vector2> Pointer = () => Input.mousePosition;
    public static Func<float> Scroll = () => Input.mouseScrollDelta.y;
}

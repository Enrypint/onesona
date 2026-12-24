using System;
using UnityEngine;

namespace Sona.Unity;

/// <summary>The keyboard and the mouse. In games that only use Unity's newer input the old one throws. Their mods put something else here.</summary>
public static class Keys
{
    public static Func<KeyCode, bool> Pressed = Input.GetKeyDown, Held = Input.GetKey;
    public static Func<bool> Click = () => Input.GetMouseButton(0);
    public static Func<Vector2> Pointer = () => Input.mousePosition;
    public static Func<float> Scroll = () => Input.mouseScrollDelta.y;
}

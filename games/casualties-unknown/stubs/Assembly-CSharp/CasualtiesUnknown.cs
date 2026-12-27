using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

public class Body : MonoBehaviour
{
    public Limb[] limbs;
    public Talker talker;
    public int charType;

    public extern bool alive { get; }
    public extern bool conscious { get; }
    public extern bool isDying { get; }

    public extern bool Attack(AttackInfo atk, int slot);
}

public class Limb : MonoBehaviour
{
    public float skinHealth, muscleHealth;
    public ProstheticInfo prostheticInfo;

    public struct ProstheticInfo
    {
        public bool hasProsthetic;
    }
}

public class AttackInfo { }

public class FacialExpression : MonoBehaviour
{
    public SpriteRenderer eyes, head, nosebleedSprite;
    public List<Eye> eyeList;
    public Sprite defaultHeadMouth, defaultHeadMouthHalf;
}

public class TailScript : MonoBehaviour { }

public struct Eye
{
    public Sprite front, back;
}

public class MenuExperimentBlink : MonoBehaviour
{
    public Image outline, shine;
}

public class WorldGeneration : MonoBehaviour
{
    public static WorldGeneration world;
    public RectTransform[] genRects;
    public Image cutsceneOver;
    public Sprite[] cutsceneImages;
}

public class Talker : MonoBehaviour
{
    public float timeSinceTalked;
    public string currentString;
}

public class PlayerCamera : MonoBehaviour
{
    public static PlayerCamera main;
    public Body body;
}

public class PauseHandler : MonoBehaviour
{
    public static PauseHandler main;
    public bool isPaused;
}

public class ConsoleScript : MonoBehaviour
{
    public static ConsoleScript instance;
    public bool active;
}

public static class KeyBinds
{
    public static extern KeyCode GetBind(string action);
}

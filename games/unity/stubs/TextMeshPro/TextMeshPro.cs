using UnityEngine;
using UnityEngine.UI;

// MelonLoader puts "Il2Cpp" before the names of everything that is not Unity's own, BepInEx does not.
#if MELONLOADER
namespace Il2CppTMPro;
#else
namespace TMPro;
#endif

public class TMP_FontAsset : TMP_Asset { }

public abstract class TMP_Asset : ScriptableObject { }

public abstract class TMP_Text : MaskableGraphic
{
    public virtual extern string text { get; set; }
    public extern TMP_FontAsset font { get; set; }
    public virtual extern Material fontSharedMaterial { get; set; }
    public extern float fontSize { get; set; }
    public extern bool richText { get; set; }
    public extern TextAlignmentOptions alignment { get; set; }
    public extern bool enableWordWrapping { get; set; }
    public extern TextOverflowModes overflowMode { get; set; }
}

public class TextMeshProUGUI : TMP_Text { }

public class TMP_InputField : Selectable { }

public enum TextAlignmentOptions { Left = 513, Center = 514, Right = 516 }

public enum TextOverflowModes { Overflow, Ellipsis }

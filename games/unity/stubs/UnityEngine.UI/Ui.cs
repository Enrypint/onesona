using UnityEngine.Events;
using UnityEngine.EventSystems;

namespace UnityEngine.EventSystems
{
    public abstract class UIBehaviour : MonoBehaviour { }

    public class EventSystem : UIBehaviour
    {
        public static extern EventSystem current { get; set; }
        public extern GameObject currentSelectedGameObject { get; }
    }
}

namespace UnityEngine.UI
{
    public abstract class Graphic : UIBehaviour
    {
        public virtual extern Color color { get; set; }
        public virtual extern bool raycastTarget { get; set; }
        public extern RectTransform rectTransform { get; }
        public extern CanvasRenderer canvasRenderer { get; }
    }

    public abstract class MaskableGraphic : Graphic { }

    public class Image : MaskableGraphic
    {
        public enum Type { Simple, Sliced, Tiled, Filled }

        public extern Sprite sprite { get; set; }
        public extern Type type { get; set; }
        public extern float pixelsPerUnitMultiplier { get; set; }
    }

    public class RawImage : MaskableGraphic
    {
        public extern Texture texture { get; set; }
        public extern Rect uvRect { get; set; }
    }

    public struct ColorBlock
    {
        public extern Color normalColor { get; set; }
        public extern Color highlightedColor { get; set; }
        public extern Color pressedColor { get; set; }
        public extern Color selectedColor { get; set; }
        public extern float fadeDuration { get; set; }
    }

    public class Selectable : UIBehaviour
    {
        public extern Graphic targetGraphic { get; set; }
        public extern ColorBlock colors { get; set; }
        public extern bool interactable { get; set; }
    }

    public class Button : Selectable
    {
        public class ButtonClickedEvent : UnityEvent { }

        public extern ButtonClickedEvent onClick { get; set; }
    }

    public class Scrollbar : Selectable
    {
        public enum Direction { LeftToRight, RightToLeft, BottomToTop, TopToBottom }

        public extern RectTransform handleRect { get; set; }
        public extern Direction direction { get; set; }
    }

    public class ScrollRect : UIBehaviour
    {
        public enum MovementType { Unrestricted, Elastic, Clamped }

        public enum ScrollbarVisibility { Permanent, AutoHide, AutoHideAndExpandViewport }

        public extern RectTransform content { get; set; }
        public extern RectTransform viewport { get; set; }
        public extern bool horizontal { get; set; }
        public extern MovementType movementType { get; set; }
        public extern float scrollSensitivity { get; set; }
        public extern Scrollbar verticalScrollbar { get; set; }
        public extern ScrollbarVisibility verticalScrollbarVisibility { get; set; }
    }

    public static class LayoutUtility
    {
        public static extern float GetPreferredWidth(RectTransform rect);
    }

    public class RectMask2D : UIBehaviour { }

    public abstract class BaseRaycaster : UIBehaviour { }

    public class GraphicRaycaster : BaseRaycaster { }

    public class CanvasScaler : UIBehaviour
    {
        public enum ScaleMode { ConstantPixelSize, ScaleWithScreenSize, ConstantPhysicalSize }

        public extern ScaleMode uiScaleMode { get; set; }
        public extern Vector2 referenceResolution { get; set; }
        public extern float matchWidthOrHeight { get; set; }
    }
}

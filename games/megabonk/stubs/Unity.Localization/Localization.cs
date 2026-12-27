namespace UnityEngine.Localization
{
    public class Locale : ScriptableObject
    {
        public extern LocaleIdentifier Identifier { get; set; }
    }

    // A struct in Unity. The loader makes classes of structs that hold a string or another object.
    public class LocaleIdentifier
    {
        public extern string Code { get; }
    }
}

namespace UnityEngine.Localization.Settings
{
    public class LocalizationSettings : ScriptableObject
    {
        public static extern Locale SelectedLocale { get; set; }
    }
}

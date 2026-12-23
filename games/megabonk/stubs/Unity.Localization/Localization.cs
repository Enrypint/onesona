namespace UnityEngine.Localization
{
    public class Locale : ScriptableObject
    {
        public extern LocaleIdentifier Identifier { get; set; }
    }

    public struct LocaleIdentifier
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

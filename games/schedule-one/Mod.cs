using MelonLoader;
using Sona.Unity;
using UnityEngine;

[assembly: MelonInfo(typeof(Sona.ScheduleOne.Mod), "Sona", "0.1.0", "Onesona contributors")]
[assembly: MelonGame("TVGS", "Schedule I")]

namespace Sona.ScheduleOne;

/// <summary>Where MelonLoader starts Sona and calls it every frame.</summary>
public sealed class Mod : MelonMod
{
    MelonPreferences_Entry<KeyCode> menuKey = null!, wheelKey = null!;

    public override void OnInitializeMelon()
    {
        MelonPreferences_Category keys = MelonPreferences.CreateCategory("Sona");
        menuKey = keys.CreateEntry("MenuKey", KeyCode.F7);
        wheelKey = keys.CreateEntry("WheelKey", KeyCode.Z);
        Texts.Russian = Application.systemLanguage == SystemLanguage.Russian;
        Engine.Start("schedule-one", LoggerInstance.Msg);
    }

    public override void OnSceneWasInitialized(int index, string name) => People.EnterScene(name);

    /// <summary>After the game has animated everybody.</summary>
    public override void OnLateUpdate() => Engine.Frame(() =>
    {
        People.Update(Time.deltaTime);
        Picker.Update(menuKey.Value, wheelKey.Value, Time.unscaledDeltaTime);
    });

    public override void OnDeinitializeMelon() => Engine.Stop();
}

using Il2CppScheduleOne.AvatarFramework;
using Il2CppScheduleOne.Combat;
using Il2CppScheduleOne.PlayerScripts.Health;
using UnityEngine;

namespace Il2CppScheduleOne
{
    public class GameInput : MonoBehaviour
    {
        public static extern bool IsTyping { get; set; }
        public static extern Vector2 MouseDelta { get; }
        public static extern float MouseScrollDelta { get; }

        public static extern bool GetButton(ButtonCode buttonCode);
        public static extern bool GetButtonDown(ButtonCode buttonCode);
        public extern void Exit(ExitType type);

        public enum ButtonCode { PrimaryClick, SecondaryClick }
    }

    public enum ExitType { }
}

namespace Il2CppScheduleOne.DevUtilities
{
    public abstract class Singleton<T> : MonoBehaviour where T : Singleton<T>
    {
        public static extern T Instance { get; }
        public static extern bool InstanceExists { get; }
    }

    public abstract class PlayerSingleton<T> : MonoBehaviour where T : PlayerSingleton<T>
    {
        public static extern T Instance { get; }
        public static extern bool InstanceExists { get; }
    }
}

namespace Il2CppScheduleOne.AvatarFramework
{
    public class Avatar : MonoBehaviour
    {
        public extern Transform BodyContainer { get; set; }
        public extern Transform LeftHandContainer { get; }
        public extern Transform RightHandContainer { get; }
        public extern bool IsCulled { get; }
    }
}

namespace Il2CppScheduleOne.PlayerScripts
{
    public class Player : MonoBehaviour
    {
        public static extern Player Local { get; set; }
        public static extern Il2CppSystem.Collections.Generic.List<Player> PlayerList { get; set; }
        public extern AvatarFramework.Avatar Avatar { get; set; }
        public extern PlayerHealth Health { get; set; }
        public extern string PlayerCode { get; }
        public extern bool ThirdPersonMeshesVisibleToLocalPlayer { get; }
        public extern bool IsSleeping { get; }
        public extern bool IsUnconscious { get; }
    }

    public class PlayerCamera : DevUtilities.PlayerSingleton<PlayerCamera>
    {
        public extern void SetCanLook(bool c);
        public extern void AddActiveUIElement(string name);
        public extern void RemoveActiveUIElement(string name);
    }

    public class PlayerMovement : DevUtilities.PlayerSingleton<PlayerMovement>
    {
        public extern bool CanMove { get; set; }
    }

    public class ViewmodelAvatar : DevUtilities.Singleton<ViewmodelAvatar>
    {
        public extern AvatarFramework.Avatar Avatar { get; set; }
        public extern Transform RightHandContainer { get; set; }
        public extern bool IsVisible { get; }
    }
}

namespace Il2CppScheduleOne.PlayerScripts.Health
{
    public class PlayerHealth : MonoBehaviour
    {
        public extern float CurrentHealth { get; }
        public extern bool IsAlive { get; }
    }
}

namespace Il2CppScheduleOne.Combat
{
    public class Impact : Il2CppSystem.Object
    {
        public extern bool IsPlayerImpact(out PlayerScripts.Player player);
    }
}

namespace Il2CppScheduleOne.NPCs
{
    public class NPC : MonoBehaviour
    {
        public extern NPCHealth Health { get; set; }
    }

    public class NPCHealth : MonoBehaviour
    {
        public extern bool IsDead { get; }
        public extern bool IsKnockedOut { get; }
    }
}

namespace Il2CppScheduleOne.UI
{
    public class HUD : DevUtilities.Singleton<HUD>
    {
        public extern Canvas canvas { get; set; }
    }

    public class PauseMenu : DevUtilities.Singleton<PauseMenu>
    {
        public extern bool IsPaused { get; }
    }
}

namespace Il2CppScheduleOne.UI.MainMenu
{
    public class MainMenuRig : MonoBehaviour
    {
        public extern AvatarFramework.Avatar Avatar { get; set; }
    }

    public class SettingsScreen : MonoBehaviour { }
}

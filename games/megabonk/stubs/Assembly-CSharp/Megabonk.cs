using Assets.Scripts.Inventory__Items__Pickups;
using Il2CppInterop.Runtime.InteropTypes.Arrays;
using UnityEngine;

public class PlayerRenderer : MonoBehaviour
{
    public extern GameObject rendererObject { get; set; }
    public extern SkinnedMeshRenderer renderer { get; set; }
    public extern CharacterData characterData { get; set; }
    public extern SkinData skinData { get; set; }
}

public class CharacterDisplay : MonoBehaviour
{
    public extern PlayerRenderer playerRenderer { get; set; }
}

public class CharacterData : ScriptableObject
{
    public extern float colliderHeight { get; set; }
}

public class SkinData : ScriptableObject
{
    public extern Il2CppReferenceArray<Material> materials { get; set; }
}

public class PlayerMovement : MonoBehaviour
{
    public extern bool grounded { get; set; }
    public extern bool IsGrinding();
    public extern Vector3 GetVelocity();
}

public class PlayerInput : MonoBehaviour
{
    public extern bool aiming { get; set; }
    public extern void ManualRotation();
    public extern void MovementInput();
}

public class PlayerInventory : Il2CppSystem.Object
{
    public extern PlayerHealth playerHealth { get; set; }
}

public class UiManager : MonoBehaviour
{
    public static extern UiManager Instance { get; set; }
    public extern GameObject hud { get; set; }
    public extern CanvasGroup hudGroup { get; set; }
    public extern PauseUi pause { get; set; }
}

public class PauseUi : MonoBehaviour
{
    public extern bool CanPause();
    public extern bool IsPaused();
    public extern void Pause();
    public extern void Resume();
}

public class GameManager : MonoBehaviour
{
    public static extern GameManager Instance { get; set; }
    public extern bool isGameOver { get; set; }
}

public class MyButton : MonoBehaviour { }

public class SteamLeaderboardsManagerNew : Il2CppSystem.Object
{
    public static extern void QueueLeaderboardUpload(string leaderboardName, int score, Il2CppStructArray<int> details, bool isFriendsLb);
    public static extern void UploadLeaderboardScore(string leaderboardName, int score, Il2CppStructArray<int> details, bool isFriendsLb);
}

namespace Assets.Scripts.Actors.Player
{
    public class MyPlayer : MonoBehaviour
    {
        public static extern MyPlayer Instance { get; set; }
        public extern PlayerRenderer playerRenderer { get; set; }
        public extern PlayerMovement playerMovement { get; set; }
        public extern PlayerInventory inventory { get; set; }
    }
}

namespace Assets.Scripts.Inventory__Items__Pickups
{
    public class PlayerHealth : Il2CppSystem.Object
    {
        public extern int maxHp { get; set; }
        public extern int GetCombinedHp();
        public extern bool IsDead();
    }
}

namespace Assets.Scripts.Steam
{
    public class Leaderboards : Il2CppSystem.Object
    {
        public static extern void UploadScore(int score);
    }
}

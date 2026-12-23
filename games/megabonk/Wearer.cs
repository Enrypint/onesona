using System.Linq;
using Assets.Scripts.Actors.Player;
using Assets.Scripts.Inventory__Items__Pickups;
using Sona.Unity;
using UnityEngine;

namespace Sona.Megabonk;

/// <summary>Puts the avatar in place of the player's character, in a run and in the character menu. The characters range from a fox to a
/// bush, so the avatar does not copy their bones. It walks, runs and falls by itself.</summary>
static class Wearer
{
    /// <summary>A character is about 3.85 units tall.</summary>
    const float MetersPerUnit = 0.45f;
    const float LowHealth = 0.25f;

    static GameObject? model;
    static Character? character;
    static CharacterDisplay? display;
    static float findIn;
    static int health;
    static bool alive;

    /// <summary>Who wears the avatar, in a run or in the menu.</summary>
    public static Character? Character => character;

    /// <summary>Null until the game has shown a character, whose material is copied.</summary>
    public static Paint? Paint { get; private set; }

    /// <summary>True once an avatar was seen in this run, and until the player is back in the character menu.</summary>
    public static bool ChangedThisRun { get; private set; }

    public static void Update(float seconds)
    {
        MyPlayer player = MyPlayer.Instance;
        bool running = player != null;
        PlayerRenderer? renderer = running ? player!.playerRenderer : InMenu(seconds);
        if (!running && renderer != null) ChangedThisRun = false;

        GameObject? now = renderer == null ? null : renderer.rendererObject;
        if (now != model) Enter(renderer, now);
        if (character == null) return;
        if (running) Follow(player!);
        character.Update(seconds);
        if (running && character.Dressed) ChangedThisRun = true;
    }

    /// <summary>The game makes a new model for every run and for every character that the menu shows.</summary>
    static void Enter(PlayerRenderer? renderer, GameObject? now)
    {
        character?.Dispose();
        character = null;
        model = null;
        if (now == null || renderer!.skinData == null || renderer.characterData == null) return;

        model = now;
        Paint ??= CopyPaint(renderer.skinData.materials[0]);
        character = Character.Me(new Skeleton(now.transform, renderer.characterData.colliderHeight, MetersPerUnit), Paint);
        // The hat is among them: where a hat sits on a head is only known for the game's own characters.
        character.Originals = now.GetComponentsInChildren<Renderer>(true).ToArray();
        character.Layer = renderer.renderer.gameObject.layer;
        (alive, health) = (true, 0);
    }

    static void Follow(MyPlayer player)
    {
        PlayerMovement movement = player.playerMovement;
        Vector3 velocity = movement.GetVelocity();
        velocity.y = 0;
        // On a rail the avatar stands, as on a skateboard.
        bool grinding = movement.IsGrinding();
        character!.Move(grinding ? 0 : velocity.magnitude * MetersPerUnit, !grinding && !movement.grounded);

        PlayerHealth body = player.inventory.playerHealth;
        int left = body.GetCombinedHp();
        if (left < health) character.Report(Trigger.Damaged, (float)(health - left) / body.maxHp);
        if (alive && body.IsDead()) character.Report(Trigger.Dying);
        (health, alive) = (left, !body.IsDead());
        character.Report(Trigger.Dead, !alive);
        character.Report(Trigger.LowHealth, alive && body.GetHpRatio() < LowHealth);
    }

    static PlayerRenderer? InMenu(float seconds)
    {
        findIn -= seconds;
        if (display == null && findIn <= 0)
        {
            findIn = 0.5f;
            display = Object.FindObjectOfType<CharacterDisplay>();
        }
        return display == null ? null : display.playerRenderer;
    }

    /// <summary>The game's toon shader only works with keywords that its own materials use, so one of those is the base.</summary>
    static Paint CopyPaint(Material original)
    {
        Material Copy()
        {
            var copy = new Material(original) { hideFlags = HideFlags.DontUnloadUnusedAsset };
            copy.EnableKeyword("_MK_ALBEDO_MAP");
            return copy;
        }

        Material cutout = Copy();
        cutout.SetFloat("_AlphaClipping", 1);
        cutout.EnableKeyword("_MK_ALPHA_CLIPPING");
        return new Paint
        {
            Opaque = Copy(),
            Cutout = cutout,
            Texture = "_AlbedoMap",
            Color = "_AlbedoColor",
            Cutoff = "_AlphaCutoff",
            Sides = "_RenderFace",
            EmissionKeyword = "_MK_EMISSION",
        };
    }
}

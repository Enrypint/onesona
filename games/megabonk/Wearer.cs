using System.Linq;
using Assets.Scripts.Actors.Player;
using Assets.Scripts.Inventory__Items__Pickups;
using Sona.Unity;
using UnityEngine;
using UnityEngine.Rendering;

namespace Sona.Megabonk;

/// <summary>Puts the avatar in place of the player's character, in a run and in the character menu. The characters range from a fox to a
/// bush, so the avatar does not copy their bones. It walks, runs and falls by itself.</summary>
static class Wearer
{
    /// <summary>A character is about 3.85 units tall.</summary>
    const float MetersPerUnit = 0.45f;
    const string Texture = "_AlbedoMap", Clipping = "_MK_ALPHA_CLIPPING", Glow = "_MK_EMISSION", Shine = "_MK_SPECULAR_ISOTROPIC";
    /// <summary>What some skins have and an avatar should not.</summary>
    static readonly string[] Special = { Clipping, Glow, Shine, "_MK_EMISSION_MAP", "_MK_IRIDESCENCE_DEFAULT", "_MK_RIM_DEFAULT", "_MK_OUTLINE_NOISE" };
    /// <summary>The bit in the stencil buffer that marks where an avatar is.</summary>
    const int Mark = 128;

    static GameObject? model;
    static Character? character;
    static CharacterDisplay? display;
    static float findIn;

    /// <summary>Who wears the avatar, in a run or in the menu.</summary>
    public static Character? Character => character;

    /// <summary>Null until the game has loaded the looks of its characters, whose material is copied. No character has to be on screen.</summary>
    public static Paint? Paint => paint ??= FindPaint();
    static Paint? paint;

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
        if (now == null || renderer!.skinData == null || renderer.characterData == null || Paint == null) return;

        model = now;
        character = Character.Me(new Skeleton(now.transform, renderer.characterData.colliderHeight, MetersPerUnit), Paint);
        // The hat is among them: where a hat sits on a head is only known for the game's own characters.
        character.Originals = now.GetComponentsInChildren<Renderer>(true).ToArray();
        character.Layer = renderer.renderer.gameObject.layer;
    }

    static void Follow(MyPlayer player)
    {
        PlayerMovement movement = player.playerMovement;
        Vector3 velocity = movement.GetVelocity();
        velocity.y = 0;
        PlayerHealth body = player.inventory.playerHealth;
        GameManager game = GameManager.Instance;
        // On a rail the avatar stands, as on a skateboard. And when the run ends, the body keeps its last speed.
        bool still = movement.IsGrinding() || body.IsDead() || game != null && game.isGameOver;
        character!.Move(still ? 0 : velocity.magnitude * MetersPerUnit, !still && !movement.grounded);

        character.Watch((float)body.GetCombinedHp() / body.maxHp, !body.IsDead());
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

    static Paint? FindPaint()
    {
        Material? original = Resources.FindObjectsOfTypeAll<SkinData>()
            .Select(skin => skin.materials is { Length: > 0 } materials ? materials[0] : null)
            .Where(material => material != null && material.HasProperty(Texture))
            // Skins that have to be won glow or are see-through.
            .OrderByDescending(material => material!.name.EndsWith("default"))
            .FirstOrDefault();
        return original == null ? null : CopyPaint(original);
    }

    /// <summary>The game only has the variants of its toon shader that its own materials use. Something else is drawn without its texture.</summary>
    static Paint CopyPaint(Material original)
    {
        // Every tuft of fur would get a line of its own. The avatar marks where it is, and the line only appears next to that.
        Material Copy(bool line)
        {
            var copy = new Material(original) { hideFlags = HideFlags.DontUnloadUnusedAsset };
            foreach (string keyword in Special) copy.DisableKeyword(keyword);
            copy.EnableKeyword("_MK_ALBEDO_MAP");
            foreach (string pass in new[] { "ForwardBase", "ForwardAdd", "ShadowCaster" }) copy.SetShaderPassEnabled(pass, !line);
            copy.SetShaderPassEnabled("Always", line);
            copy.SetFloat("_StencilRef", Mark);
            copy.SetFloat("_StencilReadMask", Mark);
            copy.SetFloat("_StencilWriteMask", Mark);
            copy.SetFloat("_StencilComp", (float)(line ? CompareFunction.NotEqual : CompareFunction.Always));
            copy.SetFloat("_StencilPass", (float)(line ? StencilOp.Keep : StencilOp.Replace));
            return copy;
        }

        // The variant with holes and a texture also shines.
        Material cutout = Copy(line: false);
        cutout.SetFloat("_AlphaClipping", 1);
        cutout.EnableKeyword(Clipping);
        cutout.EnableKeyword(Shine);
        cutout.SetColor("_SpecularColor", Color.black);
        Material outline = Copy(line: true);
        outline.renderQueue = (int)RenderQueue.AlphaTest;
        return new Paint
        {
            Opaque = Copy(line: false),
            Cutout = cutout,
            Outline = outline,
            Texture = Texture,
            Color = "_AlbedoColor",
            Cutoff = "_AlphaCutoff",
            Sides = "_RenderFace",
            EmissionKeyword = Glow,
            EmissionMapKeyword = "_MK_EMISSION_MAP",
            CutoutGlows = false,
        };
    }
}

using System;
using System.Collections.Generic;
using System.Linq;
using RoR2;
using RoR2.SurvivorMannequins;
using Sona.Unity;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.RiskOfRain2;

/// <summary>Knows who wears an avatar: the survivor of every player, in the lobby, in a run and dead on the ground. Everybody else stays as they
/// are, also the player's own drones and turrets.</summary>
static class People
{
    /// <summary>In seconds.</summary>
    const float Patience = 1;
    /// <summary>Found by photographing avatars on 28 stages.</summary>
    const float SunCounts = 0.15f;

    static readonly Cast Cast = new();
    static readonly Dictionary<CharacterModel, Survivor> Survivors = new();
    static readonly HashSet<CharacterModel> Here = new();
    static SurvivorMannequinSlotController[] places = new SurvivorMannequinSlotController[0];
    static Light[] suns = new Light[0];
    static float nextLook, nextSun;

    /// <summary>Null until the game has shown a survivor, whose shader avatars have, too.</summary>
    public static Paint? Paint { get; private set; }

    public static Sona.Unity.Character? Me { get; private set; }

    public static bool ShowsItems => Sona.Unity.Engine.State.Option("items", true);

    public static void Update(float seconds)
    {
        Me = null;
        NetworkUser? me = NetworkUser.readOnlyLocalPlayersList.FirstOrDefault();
        Sona.Unity.Engine.Online(me != null && NetworkUser.readOnlyInstancesList.Count > 1 ? Id(me) : null);
        foreach (NetworkUser user in NetworkUser.readOnlyInstancesList)
        {
            string? player = Id(user);
            // Others on this computer look like themselves: there is only one avatar here.
            if (user != me && (player == null || user.localUser != null)) continue;
            CharacterBody? body = user.master == null ? null : user.master.GetBody();
            bool shown = false;
            if (body != null) shown = Show(ModelOf(body), body, BodyCatalog.GetBodyName(body.bodyIndex), user == me ? null : player);
            else if (Place(user) is { } place) shown = Show(place.mannequinInstanceTransform.GetComponentInChildren<CharacterModel>(), null, place.currentSurvivorDef.bodyPrefab.name, user == me ? null : player);
            if (!shown && user != me) Cast.Name(user.GetInstanceID(), player!, user.transform);
        }
        foreach (CharacterModel model in Survivors.Keys.Where(model => model == null || (!Here.Contains(model) && !Survivors[model].Fell)).ToList())
        {
            Survivors[model].Dispose();
            Survivors.Remove(model);
        }
        if (Paint != null) Paint.Tint = Balance();
        foreach (Survivor survivor in Survivors.Values)
        {
            survivor.Update(seconds);
            if (survivor.IsMe) Me = survivor.Wearer;
        }
        Here.Clear();
        Cast.Sweep();
    }

    static bool Show(CharacterModel? model, CharacterBody? body, string kind, string? player)
    {
        if (model == null || !Survivor.IsReady(model)) return false;
        Here.Add(model);
        Paint ??= MakePaint(model);
        if (Paint == null) return false;
        if (Survivors.TryGetValue(model, out Survivor known) && known.Player == player) return true;
        known?.Dispose();
        Survivors[model] = new Survivor(model, body, kind, player, Paint);
        return true;
    }

    /// <summary>The game takes the model out of the body.</summary>
    static CharacterModel? ModelOf(CharacterBody body)
    {
        Transform? model = body.modelLocator == null ? null : body.modelLocator.modelTransform;
        return model == null ? null : model.GetComponent<CharacterModel>();
    }

    /// <summary>Where a player stands in the lobby.</summary>
    static SurvivorMannequinSlotController? Place(NetworkUser user)
    {
        if (PreGameController.instance == null) return null;
        if (Time.unscaledTime > nextLook)
        {
            nextLook = Time.unscaledTime + Patience;
            places = Object.FindObjectsOfType<SurvivorMannequinSlotController>();
        }
        return places.FirstOrDefault(place => place != null && place.networkUser == user && place.mannequinInstanceTransform != null && place.currentSurvivorDef != null);
    }

    /// <summary>The same on every computer: a number from Steam, or a text from Epic.</summary>
    static string? Id(NetworkUser user)
    {
        NetworkUserId id = user.id;
        return !id.HasValidValue() ? null : string.IsNullOrEmpty(id.strValue) ? id.value.ToString() : id.strValue;
    }

    /// <summary>What light comes from everywhere has a strong colour on many stages, often blue, and nobody would know their avatar again. So
    /// avatars get as much of the opposite. The sun counts little and keeps most of its colour.</summary>
    static Color Balance()
    {
        if (Time.unscaledTime > nextSun)
        {
            nextSun = Time.unscaledTime + Patience;
            suns = Object.FindObjectsOfType<Light>().Where(light => light.type == LightType.Directional).ToArray();
        }
        // The first number for each colour is the mean of all directions.
        SphericalHarmonicsL2 around = RenderSettings.ambientProbe;
        var light = new Color(around[0, 0], around[1, 0], around[2, 0]);
        foreach (Light sun in suns.Where(sun => sun != null)) light += sun.color.linear * sun.intensity * SunCounts;
        float grey = light.grayscale;
        return grey < 0.001f ? Color.white : new Color(Opposite(light.r), Opposite(light.g), Opposite(light.b)).gamma;

        // Four times is enough for any light.
        float Opposite(float part) => grey / Mathf.Max(part, grey / 4);
    }

    /// <summary>With the game's own shader, avatars have the same light as survivors.</summary>
    static Paint? MakePaint(CharacterModel model)
    {
        Material sample = model.baseRendererInfos.Select(part => part.defaultMaterial).FirstOrDefault(material => material != null && material.shader.name.EndsWith("Standard", StringComparison.Ordinal));
        if (sample == null) return null;

        Material Make(bool holes)
        {
            var material = new Material(sample.shader) { hideFlags = HideFlags.DontUnloadUnusedAsset };
            // Characters do not get the marks that blood and fire leave on the ground.
            material.SetFloat("_DecalLayer", 2);
            if (!holes) return material;
            material.EnableKeyword("CUTOUT");
            material.SetFloat("_EnableCutout", 1);
            return material;
        }

        return new Paint { Opaque = Make(false), Cutout = Make(true), EmissionColor = "_EmColor", EmissionTexture = "_EmTex" };
    }
}

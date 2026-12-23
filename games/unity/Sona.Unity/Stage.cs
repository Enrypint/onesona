using System;
using System.Linq;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace Sona.Unity;

/// <summary>A place far below the world with a camera and light of its own, where an avatar stands for a picture. It looks the same at noon
/// and at night.</summary>
sealed class Stage : IDisposable
{
    const float Lamp = 0.9f, Sky = 0.45f;
    /// <summary>The names by which Unity's shaders know the light of the sky.</summary>
    static readonly string[] SkyValues = { "unity_SHAr", "unity_SHAg", "unity_SHAb", "unity_SHBr", "unity_SHBg", "unity_SHBb", "unity_SHC" };

    /// <summary>The game's suns, which leave the stages out for as long as there are any.</summary>
    static Light[] suns = new Light[0];
    static int stages;

    readonly int mask;
    readonly Camera camera;
    readonly Light light;

    public readonly Vector3 Place;
    public readonly RenderTexture Picture;

    /// <summary>Stages that are used at the same time stand at different places <paramref name="aside"/>. The game's own cameras must not
    /// draw the <paramref name="layer"/> there. The size is in pixels.</summary>
    public Stage(int layer, int width, int height, float aside = 0)
    {
        mask = 1 << layer;
        if (stages++ == 0) suns = Object.FindObjectsOfType<Light>(true).Where(light => light.type == LightType.Directional && (light.cullingMask & mask) != 0).ToArray();
        foreach (Light sun in suns.Where(sun => sun != null)) sun.cullingMask &= ~mask;

        Place = new Vector3(aside, -1000, 0);
        Picture = new RenderTexture(width, height, 24) { hideFlags = HideFlags.DontUnloadUnusedAsset, antiAliasing = 4 };

        camera = Add("Camera").AddComponent<Camera>();
        camera.enabled = false;
        camera.targetTexture = Picture;
        camera.cullingMask = mask;
        camera.clearFlags = CameraClearFlags.SolidColor;
        camera.backgroundColor = Color.clear;
        // Otherwise a game may draw into a format that cannot be see-through.
        camera.allowHDR = false;
        camera.fieldOfView = 25;
        camera.nearClipPlane = 0.1f;
        camera.farClipPlane = 20;

        light = Add("Light").AddComponent<Light>();
        light.enabled = false;
        light.type = LightType.Directional;
        light.cullingMask = mask;
        light.intensity = Lamp;
        light.transform.rotation = Quaternion.Euler(25, 165, 0);
    }

    /// <summary>Something that outlives the scenes of the game.</summary>
    public static GameObject Add(string name)
    {
        var thing = new GameObject($"Sona {name}");
        Object.DontDestroyOnLoad(thing);
        return thing;
    }

    /// <summary>Gives a renderer even light from all sides instead of the light of the game's sky, which is black at night.</summary>
    public static void Brighten(Renderer renderer)
    {
        var sky = new MaterialPropertyBlock();
        foreach (string value in SkyValues) sky.SetVector(Shader.PropertyToID(value), new Vector4(0, 0, 0, value.StartsWith("unity_SHA") ? Sky : 0));
        renderer.lightProbeUsage = LightProbeUsage.CustomProvided;
        renderer.SetPropertyBlock(sky);
    }

    /// <summary>Takes the picture. The camera steps back until an avatar of this height fits, whether it is a child or a giant.</summary>
    public void Shoot(float height)
    {
        camera.transform.position = Place + new Vector3(0, height * 0.5f, height * 2.6f);
        camera.transform.rotation = Quaternion.Euler(0, 180, 0);
        light.enabled = true;
        camera.Render();
        light.enabled = false;
    }

    public void Dispose()
    {
        if (--stages == 0)
        {
            foreach (Light sun in suns.Where(sun => sun != null)) sun.cullingMask |= mask;
        }
        Object.Destroy(camera.gameObject);
        Object.Destroy(light.gameObject);
        Object.Destroy(Picture);
    }
}

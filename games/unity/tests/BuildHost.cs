using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.Build.Reporting;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;

/// <summary>Runs inside the Unity editor and builds the player that <c>screenshots.ps1</c> starts.</summary>
public static class BuildHost
{
    public static void Run()
    {
        Directory.CreateDirectory("Assets/Resources");
        // The player only contains the shader variants that some material uses.
        Save("Opaque", _ => { });
        Save("Opaque Glowing", material => material.EnableKeyword("_EMISSION"));
        Save("Cutout", Cut);
        Save("Cutout Glowing", material =>
        {
            Cut(material);
            material.EnableKeyword("_EMISSION");
        });

        var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene);
        new GameObject("Host").AddComponent<Host>();
        EditorSceneManager.SaveScene(scene, "Assets/Host.unity");
        PlayerSettings.colorSpace = ColorSpace.Linear;
        PlayerSettings.SetManagedStrippingLevel(BuildTargetGroup.Standalone, ManagedStrippingLevel.Disabled);
        BuildReport report = BuildPipeline.BuildPlayer(new[] { "Assets/Host.unity" }, "Host/Host.exe", BuildTarget.StandaloneWindows64, BuildOptions.None);
        EditorApplication.Exit(report.summary.result == BuildResult.Succeeded ? 0 : 1);
    }

    /// <summary>Makes the bundles in <c>figure</c>. They are in the repository, because the mods are built without Unity. This has to be
    /// done again only when a shader changes.</summary>
    public static void Figure()
    {
        PlayerSettings.SetUseDefaultGraphicsAPIs(BuildTarget.StandaloneWindows64, false);
        PlayerSettings.SetGraphicsAPIs(BuildTarget.StandaloneWindows64, new[] { GraphicsDeviceType.Direct3D11, GraphicsDeviceType.Direct3D12, GraphicsDeviceType.Vulkan });
        var bundles = new[] { "Figure", "Flat" }.Select(name => new AssetBundleBuild { assetBundleName = name.ToLowerInvariant() + ".bundle", assetNames = new[] { $"Assets/{name}.shader" } });
        Directory.CreateDirectory("Bundles");
        var made = BuildPipeline.BuildAssetBundles("Bundles", bundles.ToArray(), BuildAssetBundleOptions.None, BuildTarget.StandaloneWindows64);
        EditorApplication.Exit(made != null ? 0 : 1);
    }

    static void Save(string name, System.Action<Material> change)
    {
        var material = new Material(Shader.Find("Standard"));
        material.SetFloat("_Glossiness", 0.1f);
        change(material);
        AssetDatabase.CreateAsset(material, $"Assets/Resources/{name}.mat");
    }

    static void Cut(Material material)
    {
        material.EnableKeyword("_ALPHATEST_ON");
        material.renderQueue = (int)UnityEngine.Rendering.RenderQueue.AlphaTest;
    }
}

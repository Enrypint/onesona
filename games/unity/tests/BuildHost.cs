using System.IO;
using UnityEditor;
using UnityEditor.Build.Reporting;
using UnityEditor.SceneManagement;
using UnityEngine;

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

using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Sona.Unity;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

/// <summary>A tiny game without a window. It shows the shared library's characters and menus in every way the mods use, takes pictures
/// and quits.</summary>
public sealed class Host : MonoBehaviour
{
    const int TileWidth = 384, TileHeight = 512, Settle = 90;
    const float Step = 1 / 60f, Spacing = 1.8f;
    const int Row = 6;
    static readonly Vector3 Joints = Vector3.right * 20;

    readonly List<(string Name, Character Character)> shown = new();
    Paint paint;
    MenuWindow menu;
    Light sun;
    int player;
    Camera eye;
    bool good = true, wheel, dollWanted, speaks;

    static string Setting(string name) => Environment.GetEnvironmentVariable("SONA_" + name);

    void Start()
    {
        if (Setting("CROWD") != null) Crowd.Gather(Path.Combine(Setting("HOME"), "avatars"));
        if (!Engine.Start("unity-test", Debug.Log))
        {
            Application.Quit(1);
            return;
        }
        Texts.Russian = Setting("LANGUAGE") == "ru";
        // Half of the runs take the pictures as games compiled with IL2CPP do.
        if (Texts.Russian) typeof(Look).Assembly.GetType("Sona.Unity.Figure").GetField("shader", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, null);
        Engine.SetOption("speed", 1.5f);
        Engine.SetOption("words", "a \"quoted\" word");
        paint = new Paint { Opaque = Resources.Load<Material>("Opaque"), Cutout = Resources.Load<Material>("Cutout") };
        Add("standing", root => new Skeleton(root, 1.75f), 0, false);
        Add("walking", root => new Skeleton(root, 1.75f), 1.4f, false);
        Add("running", root => new Skeleton(root, 1.75f), 5, false);
        Add("falling", root => new Skeleton(root, 1.75f), 2, true);
        Add("copying a humanoid", root => new Skeleton(root, new[] { Mannequin.Make(root) }), 0, false);
        Add("arms that follow joints", root =>
        {
            // The arms in first person have the bones of a body, but their root points anywhere.
            SkinnedMeshRenderer arms = Mannequin.Make(root);
            var turned = new GameObject("Turned").transform;
            turned.SetParent(root, false);
            turned.localRotation = Quaternion.Euler(70, 20, 130);
            return new Skeleton(new Skeleton(root, new[] { arms }), turned, arms, followJoints: true);
        }, 0, false);
        shown.Last().Character.View = View.Arms;
        // These two are far away and get a picture of their own.
        Add("following usual limbs", root => new Skeleton(root, new[] { Mannequin.Make(root) }, followJoints: true), 0, false, Joints);
        Add("following long limbs", root => new Skeleton(root, new[] { Mannequin.Make(root, 1.3f) }, followJoints: true), 0, false, Joints * 1.2f);

        Transform hand = GameObject.Find("copying a humanoid").GetComponentsInChildren<Transform>().Single(one => one.name == "mixamorig:RightHand");
        shown[4].Character.Carry(Bone.RightHand, Bat(hand));
        sun = new GameObject("Sun").AddComponent<Light>();
        sun.type = LightType.Directional;
        sun.transform.rotation = Quaternion.Euler(40, 160, 0);
        eye = new GameObject("Eye") { tag = "MainCamera" }.AddComponent<Camera>();
        eye.clearFlags = CameraClearFlags.SolidColor;
        eye.backgroundColor = new Color(0.32f, 0.35f, 0.4f);
        eye.orthographic = true;
        eye.orthographicSize = 1.2f;
        eye.transform.SetPositionAndRotation(new Vector3(-(Row - 1) * Spacing / 2, 1, 10), Quaternion.Euler(0, 180, 0));
        menu = new MenuWindow(new GameLook(new[] { GameButton() }, new Color(0.085f, 0.09f, 0.105f)), paint, 5, "bottomLeft", dollOn: true, "A remark that only this game has.");
        Keys.Held = _ => wheel;
        StartCoroutine(Shoot());
    }

    /// <summary>Something for a hand to hold. As in a game, it hangs below the hand.</summary>
    Transform Bat(Transform hand)
    {
        var socket = new GameObject("Socket").transform;
        socket.SetParent(hand, false);
        var bat = new GameObject("Bat").transform;
        bat.SetParent(socket, false);
        (bat.localPosition, bat.localScale) = (new Vector3(0.35f, 0, 0.05f), new Vector3(0.7f, 0.05f, 0.05f));
        bat.gameObject.AddComponent<MeshFilter>().sharedMesh = Resources.GetBuiltinResource<Mesh>("Cube.fbx");
        bat.gameObject.AddComponent<MeshRenderer>().sharedMaterial = new Material(paint.Opaque) { color = new Color(0.75f, 0.5f, 0.3f) };
        return socket;
    }

    void Add(string name, Func<Transform, Skeleton> skeleton, float speed, bool airborne, Vector3? place = null)
    {
        var root = new GameObject(name).transform;
        root.SetPositionAndRotation(place ?? Vector3.left * (shown.Count * Spacing), Quaternion.Euler(0, 25, 0));
        Character character = Character.Me(skeleton(root), paint);
        character.Move(speed, airborne);
        shown.Add((name, character));
    }

    /// <summary>What the menu copies in a real game.</summary>
    static Button GameButton()
    {
        const int size = 16, corner = 6;
        var texture = new Texture2D(size, size);
        for (int i = 0; i < size * size; i++)
        {
            var past = new Vector2(Mathf.Max(0, Mathf.Abs(i % size - 7.5f) - 7.5f + corner), Mathf.Max(0, Mathf.Abs(i / size - 7.5f) - 7.5f + corner));
            texture.SetPixel(i % size, i / size, new Color(1, 1, 1, Mathf.Clamp01(corner + 0.5f - past.magnitude)));
        }
        texture.Apply();
        var button = new GameObject("Game button").AddComponent<Image>().gameObject.AddComponent<Button>();
        var image = button.GetComponent<Image>();
        image.sprite = Sprite.Create(texture, new Rect(0, 0, size, size), Vector2.one / 2, 100, 0, SpriteMeshType.FullRect, Vector4.one * corner);
        (image.type, image.color) = (Image.Type.Sliced, new Color(0.2f, 0.21f, 0.24f));
        ColorBlock colors = button.colors;
        (colors.highlightedColor, colors.colorMultiplier) = (new Color(1, 0.7f, 0.25f), 1);
        button.colors = colors;
        new GameObject("Words").AddComponent<TextMeshProUGUI>().transform.SetParent(button.transform);
        return button;
    }

    void LateUpdate() => Engine.Frame(() =>
    {
        shown.ForEach(one => one.Character.Update(Step));
        if (speaks) shown[player].Character.Speak(0.04f, 0.005f, Step);
        menu.Update(new Moment { Playing = true, Player = dollWanted ? shown[player].Character : null, Mouse = new Vector2(0.1f, 0.05f) }, KeyCode.F7, KeyCode.Z, Step);
    });

    IEnumerator Shoot()
    {
        while (Engine.State.Avatars.Count == 0) yield return null;
        if (Engine.State.Avatar == "") Sona.Unity.Menu.Avatars.Where(avatar => avatar.Usable).ElementAt(1).Choose();
        yield return new WaitUntil(() => shown.All(one => one.Character.Dressed) || Time.realtimeSinceStartup > 60);
        foreach (var choice in Sona.Unity.Menu.Avatars) Debug.Log($"avatar: {choice.Name} / {choice.Detail} chosen={choice.Chosen}");
        Check("options are kept", Engine.State.Option("speed", 0f) == 1.5f && Engine.State.Option("words", "") == "a \"quoted\" word" && Engine.State.Option("unknown", true));
        CheckDrag();
        CheckGarbage();

        for (int i = 0; i < Settle; i++) yield return null;
        Texture2D line = Take("characters", TileWidth * Row, TileHeight);
        for (int i = 0; i < Row; i++) CheckCovered(line, i * TileWidth, TileWidth, shown[i].Name);
        CheckJoints(shown[Row - 1]);
        CheckJoints(shown[Row]);
        CheckJoints(shown[Row + 1]);
        yield return ShootDoll();
        eye.transform.position = Joints * 1.1f + new Vector3(0, 1.4f, 10);
        eye.orthographicSize = 1.8f;
        Take("joints", 1600, 800);
        ShootCorpse();
        ShootOddBodies();
        menu.Show(true);
        for (int i = 0; i < Settle; i++) yield return null;
        shown.ForEach(one => one.Character.Visible = false);
        yield return null;

        var toggle = Engine.State.Toggles[2];
        Find(toggle.Name).onClick.Invoke();
        yield return null;
        Check("a click switches a toggle", Engine.State.Toggles[2].On != toggle.On);
        Find(toggle.Name).onClick.Invoke();
        yield return null;
        Button other = Find(Texts.Get("none"));
        float Brightness() => other.targetGraphic.canvasRenderer.GetColor().a;
        float before = Brightness();
        other.OnPointerEnter(new PointerEventData(null));
        Check("a row brightens under the mouse", before < 1 && Brightness() == 1);
        other.OnPointerExit(new PointerEventData(null));
        TakeLayer("Sona Menu", "avatars");
        Find(Texts.Get("settings")).onClick.Invoke();
        yield return null;
        foreach (var row in Sona.Unity.Menu.Settings) Debug.Log($"row: {row.Label} = {row.Value} / {row.Detail}");
        TakeLayer("Sona Menu", "settings");
        Check("the game's sun leaves the stage out", (sun.cullingMask & 1 << 5) == 0);
        menu.Show(false);
        Check("the game's sun is as before", (sun.cullingMask & 1 << 5) != 0);
        wheel = true;
        for (int i = 0; i < Settle; i++) yield return null;
        TakeLayer("Sona Wheel", "wheel");
        Engine.Stop();
        Application.Quit(good ? 0 : 1);
    }

    /// <summary>The doll in every corner, and then one after the other: walking, falling, holding something, with other toggles, and at night.</summary>
    IEnumerator ShootDoll()
    {
        const int settle = 60;
        Check("no doll while it is not wanted", GameObject.Find("Sona Doll") == null);
        (dollWanted, player) = (true, 1);
        foreach (string corner in new[] { "topLeft", "topRight", "bottomRight", "bottomLeft" })
        {
            Engine.SetOption("dollCorner", corner);
            yield return null;
            yield return null;
            TakeLayer("Sona Doll", "doll-" + corner);
        }

        Engine.SetOption("dollSize", 45);
        var sheet = new List<Color[]>();
        Vector2Int size = default;
        IEnumerator Pose(int who)
        {
            player = who;
            for (int i = 0; i < settle; i++) yield return null;
            RenderTexture.active = (RenderTexture)GameObject.Find("Sona Doll").GetComponentInChildren<RawImage>().texture;
            size = new Vector2Int(RenderTexture.active.width, RenderTexture.active.height);
            var one = new Texture2D(size.x, size.y, TextureFormat.RGBA32, false);
            one.ReadPixels(new Rect(0, 0, size.x, size.y), 0, 0);
            sheet.Add(one.GetPixels());
        }
        yield return Pose(0);
        yield return Pose(1);
        Transform walker = GameObject.Find("walking").transform;
        (Vector3 place, Quaternion turn) = (walker.position, walker.rotation);
        walker.SetPositionAndRotation(new Vector3(60, 5, -40), Quaternion.Euler(0, 200, 0));
        yield return Pose(1);
        walker.SetPositionAndRotation(place, turn);
        yield return Pose(3);
        yield return Pose(4);
        foreach (string toggle in new[] { "Red jacket", "Lantern" }) Engine.Set(Engine.State.Toggles.Single(one => one.Name == toggle), true);
        yield return Pose(0);
        foreach (string toggle in new[] { "Red jacket", "Lantern" }) Engine.Set(Engine.State.Toggles.Single(one => one.Name == toggle), false);
        speaks = true;
        yield return Pose(0);
        speaks = false;
        (sun.enabled, RenderSettings.ambientMode, RenderSettings.ambientLight) = (false, UnityEngine.Rendering.AmbientMode.Flat, Color.black);
        yield return Pose(0);
        sun.enabled = true;

        float Middle(Color[] picture) => picture.Select((pixel, i) => (i % size.x) * pixel.a).Sum() / picture.Sum(pixel => pixel.a) / size.x;
        float Share(Color[] picture) => picture.Average(pixel => pixel.a);
        Check($"the doll walks on the spot ({Middle(sheet[1]):F2}, {Middle(sheet[2]):F2})", Mathf.Abs(Middle(sheet[1]) - Middle(sheet[2])) < 0.03f && Mathf.Abs(Share(sheet[1]) - Share(sheet[2])) < 0.03f);
        float Brightness(Color[] picture) => picture.Average(pixel => pixel.grayscale * pixel.a);
        Check($"the doll is as bright at night ({Brightness(sheet[0]):F3}, {Brightness(sheet[^1]):F3})", Mathf.Abs(Brightness(sheet[0]) - Brightness(sheet[^1])) < 0.005f);
        Check($"nothing but the doll is in its picture ({sheet.Max(Share):P0})", sheet.All(picture => Share(picture) is > 0.1f and < 0.5f && picture[0].a == 0));

        var all = new Texture2D(size.x * sheet.Count, size.y, TextureFormat.RGB24, false);
        for (int i = 0; i < sheet.Count; i++) all.SetPixels(i * size.x, 0, size.x, size.y, sheet[i].Select(pixel => Color.Lerp(i == sheet.Count - 1 ? new Color(0.03f, 0.03f, 0.05f) : eye.backgroundColor, pixel, pixel.a)).ToArray());
        File.WriteAllBytes($"{Setting("PICTURES")}-doll.png", all.EncodeToPNG());

        Engine.SetOption("dollSize", 25);
        Engine.SetOption("doll", false);
        yield return null;
        yield return null;
        Check("no doll when it is off", GameObject.Find("Sona Doll") == null);
        Engine.SetOption("doll", true);
        dollWanted = false;
    }

    void Check(string what, bool passed)
    {
        good &= passed;
        Debug.Log($"check: {what}: {(passed ? "yes" : "NO")}");
    }

    /// <summary>What a click on some words reaches.</summary>
    static Button Find(string words) => FindObjectsOfType<TMP_Text>().Single(text => text.text == words).GetComponentInParent<Button>();

    /// <summary>Somebody who lies on the ground, far from where their root stayed.</summary>
    void ShootCorpse()
    {
        var root = new GameObject("Corpse").transform;
        root.position = Joints + new Vector3(0, 6, 30);
        SkinnedMeshRenderer remains = Mannequin.Make(root);
        var body = new Skeleton(root, new[] { remains });
        Transform hips = remains.bones[0];
        hips.SetPositionAndRotation(Joints + new Vector3(0, 0.12f, 0), Quaternion.Euler(-90, 60, 0));
        Character corpse = Character.Me(new Skeleton(body, root, remains, loose: true), paint);
        shown.ForEach(one => one.Character.Visible = false);
        shown.ForEach(one => one.Character.Update(0));
        for (int i = 0; i < 60; i++) corpse.Update(Step);
        eye.transform.SetPositionAndRotation(Joints + new Vector3(0, 3, 6), Quaternion.Euler(24, 180, 0));
        CheckCovered(Take("corpse", 800, 600), 0, 800, "corpse");
        float height = corpse.Find(Bone.Hips).Value.GetColumn(3).y;
        Check($"the corpse lies on the ground (hips at {height:F2} m)", height is > 0 and < 0.3f);
        corpse.Dispose();
        shown.ForEach(one => one.Character.Visible = true);
    }

    /// <summary>A body whose skin lies on its back in its file and which no root follows, as in PEAK, a robot of stiff parts without usable
    /// legs, as in R.E.P.O., and a head.</summary>
    void ShootOddBodies()
    {
        Vector3 Place(int i) => Joints + new Vector3(3 - 2 * i, 0, 60);
        shown.ForEach(one => one.Character.Visible = false);
        shown.ForEach(one => one.Character.Update(0));

        var root = new GameObject("Free").transform;
        SkinnedMeshRenderer first = Mannequin.Make(root), skin = new GameObject("Skin").AddComponent<SkinnedMeshRenderer>();
        skin.transform.SetParent(root, false);
        (skin.transform.localRotation, skin.transform.localScale) = (Quaternion.Euler(-90, 0, 0), Vector3.one * 100);
        Matrix4x4 place = root.worldToLocalMatrix * skin.transform.localToWorldMatrix;
        skin.sharedMesh = new Mesh { bindposes = first.sharedMesh.bindposes.Select(bind => bind * place).ToArray() };
        skin.bones = first.bones;
        first.bones[0].SetPositionAndRotation(Place(0) + Vector3.up * 0.95f, Quaternion.Euler(0, 25, 0));
        Character free = Character.Me(new Skeleton(skin), paint);

        root = new GameObject("Robot").transform;
        root.SetPositionAndRotation(Place(1), Quaternion.Euler(0, 25, 0));
        Transform Part(string name, Transform parent, float x, float y, Quaternion turn)
        {
            Transform part = new GameObject(name).transform;
            part.SetParent(parent, false);
            (part.localPosition, part.localRotation) = (new Vector3(x, y, 0), turn);
            return part;
        }
        Transform hips = Part("Hips", root, 0, 0.5f, Quaternion.identity), chest = Part("Chest", hips, 0, 0.3f, Quaternion.Euler(0, 15, 0)), head = Part("Head", chest, 0, 0.3f, Quaternion.Euler(-10, -30, 0));
        var joints = new List<(Bone, Transform, Matrix4x4)>
        {
            (Bone.Hips, hips, Matrix4x4.Translate(new Vector3(0, 0.6f, 0))), (Bone.Chest, chest, Matrix4x4.Translate(new Vector3(0, 0.9f, 0))), (Bone.Head, head, Matrix4x4.Translate(new Vector3(0, 1.2f, 0))),
        };
        // The left arm points forward, as with a torch, the right one down.
        foreach ((Bone bone, float x, Quaternion turn) in new[] { (Bone.LeftUpperArm, -0.2f, Quaternion.identity), (Bone.RightUpperArm, 0.2f, Quaternion.Euler(80, 0, 0)) })
        {
            joints.Add((bone, Part(bone.ToString(), chest, x, 0.2f, turn), Matrix4x4.TRS(new Vector3(x, 1.1f, 0), Quaternion.Euler(90, 0, 0), Vector3.one)));
        }
        Character robot = Character.Me(new Skeleton(root, joints), paint);

        root = new GameObject("Head").transform;
        root.SetPositionAndRotation(Place(2) + Vector3.up * 0.3f, Quaternion.Euler(0, 0, 80));
        Character only = Character.Me(new Skeleton(root, 1.75f), paint);
        only.HeadAt = root;

        for (int i = 0; i < 60; i++)
        {
            robot.Move(1.4f, false);
            foreach (Character one in new[] { free, robot, only }) one.Update(Step);
        }
        eye.transform.SetPositionAndRotation(Place(1) + new Vector3(0, 1, 10), Quaternion.Euler(0, 180, 0));
        Texture2D picture = Take("odd", 1500, 700);
        for (int i = 0; i < 3; i++) CheckCovered(picture, i * 500, 500, new[] { "a free body", "a robot", "a head" }[i]);
        CheckJoints(("Free", free));
        foreach (Character one in new[] { free, robot, only }) one.Dispose();
        shown.ForEach(one => one.Character.Visible = true);
    }

    /// <summary>With followJoints an avatar holds and touches what the game's character does, whatever their proportions.</summary>
    void CheckJoints((string Name, Character Character) one)
    {
        foreach (Bone bone in new[] { Bone.LeftHand, Bone.RightHand, Bone.LeftFoot, Bone.RightFoot })
        {
            Transform joint = GameObject.Find(one.Name).GetComponentsInChildren<Transform>().Single(joint => joint.name == "mixamorig:" + bone);
            float distance = Vector3.Distance(joint.position, one.Character.Find(bone).Value.GetColumn(3));
            Check($"{one.Name}: {bone} is on its joint ({distance * 100:F1} cm away)", distance < 0.01f);
        }
    }

    /// <summary>What happens for every person in every frame must not make work for the garbage collector.</summary>
    void CheckGarbage()
    {
        const int frames = 3000;
        var root = new GameObject("Tidy").transform;
        SkinnedMeshRenderer skin = Mannequin.Make(root);
        var cast = new Cast();
        cast.Add(1, 0, Character.Me(new Skeleton(skin), paint)).Replace(root.gameObject, part => part.gameObject.layer == 9);
        void Update()
        {
            Character one = cast.Find(1, 0);
            one.Follow(skin);
            one.Watch(1, true);
            one.Speak(0.04f, 0.005f, Step);
            one.Update(Step);
            cast.Sweep();
        }
        for (int i = 0; i < 10; i++) Update();
        GC.Collect();
        long before = GC.GetTotalMemory(true);
        for (int i = 0; i < frames; i++) Update();
        float each = (GC.GetTotalMemory(false) - before) / (float)frames;
        Check($"a person makes no garbage ({each:F1} bytes per frame)", each < 8);
        Check("the body of the game is hidden", skin.forceRenderingOff);
        cast.Sweep();
        Check("the body of the game comes back", !skin.forceRenderingOff);
        int drawn = FindObjectsOfType<MeshRenderer>().Count(one => one.GetComponent<MeshFilter>().sharedMesh != null);
        for (int i = 0; i < 3; i++)
        {
            cast.Name(1, "somebody", root);
            cast.Sweep();
        }
        Check("a player who is only named is not drawn", FindObjectsOfType<MeshRenderer>().Count(one => one.GetComponent<MeshFilter>().sharedMesh != null) == drawn && cast.Find(1, -1) is { Dressed: false });
        cast.Sweep();
        cast.Sweep();
        Check("and is forgotten when they leave", cast.Find(1, -1) == null);
        Destroy(root.gameObject);
    }

    void CheckDrag()
    {
        RectTransform layer = Look.Layer("Drag"), picture = Look.Box(layer, 100, 100, 200, 200);
        Vector2 inside = picture.TransformPoint(picture.rect.center), outside = layer.TransformPoint(layer.rect.center);
        var preview = new Preview(paint, 5, 8, 8);
        float Drag(Vector2 from)
        {
            float before = preview.Turn;
            preview.Drag(picture, from, false);
            preview.Drag(picture, from, true);
            preview.Drag(picture, from + Vector2.right * (picture.TransformPoint(50, 0, 0).x - picture.TransformPoint(0, 0, 0).x), true);
            return preview.Turn - before;
        }
        Check("a drag on the picture turns the avatar", Mathf.Abs(Drag(inside) + 90) < 0.1f && Drag(outside) == 0);
        preview.Dispose();
        Destroy(layer.gameObject);
    }

    /// <summary>Overlays only appear on a real screen, so the camera draws them here.</summary>
    void TakeLayer(string layer, string name)
    {
        var canvas = GameObject.Find(layer).GetComponent<Canvas>();
        (canvas.renderMode, canvas.worldCamera, canvas.planeDistance) = (RenderMode.ScreenSpaceCamera, eye, 1);
        CheckCovered(Take(name, Screen.width, Screen.height), 0, Screen.width, name);
        canvas.renderMode = RenderMode.ScreenSpaceOverlay;
    }

    Texture2D Take(string name, int width, int height)
    {
        var target = new RenderTexture(width, height, 24) { antiAliasing = 4 };
        eye.targetTexture = target;
        Canvas.ForceUpdateCanvases();
        eye.Render();
        RenderTexture.active = target;
        var picture = new Texture2D(width, height, TextureFormat.RGBA32, false);
        picture.ReadPixels(new Rect(0, 0, width, height), 0, 0);
        picture.Apply();
        File.WriteAllBytes($"{Setting("PICTURES")}-{name}.png", picture.EncodeToPNG());
        return picture;
    }

    /// <summary>Whether something other than the background is in a part of a picture. Arms alone cover about two percent.</summary>
    void CheckCovered(Texture2D picture, int left, int width, string name)
    {
        Color[] pixels = picture.GetPixels(left, 0, width, picture.height);
        Color background = pixels[0];
        float share = pixels.Count(pixel => Mathf.Abs(pixel.r - background.r) + Mathf.Abs(pixel.g - background.g) + Mathf.Abs(pixel.b - background.b) > 0.05f) / (float)pixels.Length;
        Check($"{name} is in the picture ({share:P1})", share > 0.01f);
    }
}

/// <summary>Twelve avatars with long names and fifteen toggles each, made from the one in the folder. One of them is broken.</summary>
static class Crowd
{
    static readonly string[] Names =
    {
        "Aurelia Windermere, Keeper of the Northern Lighthouse", "Bartholomew the Extremely Patient Tortoise", "Clockwork Harvest Assistant, Unit 7749-B",
        "Doctor Philippa Featherstonehaugh", "Eleven Raccoons in a Raincoat", "Forgotten Knight of the Ninth Winter", "Grandmother Mossback",
        "Hildegard von Klapperstein-Oberammergau", "Инженер Константин Верхнеудинский", "Королева подводной библиотеки", "Ночной сторож старой обсерватории", "Ян",
    };
    static readonly string[] Toggles = { "Winter boots with fur lining", "Очки для чтения", "Backpack", "Umbrella", "Left glove", "Right glove", "Freckles", "Very long embroidered ceremonial cape" };

    public static void Gather(string folder)
    {
        string pip = Directory.GetDirectories(folder).Single(), json = File.ReadAllText(Path.Combine(pip, "sona.json"));
        string more = string.Concat(Toggles.Select(name => $"\"{name}\": {{ \"shapes\": {{ \"happy\": 0 }} }}, "));
        for (int i = 0; i < Names.Length; i++)
        {
            string copy = Path.Combine(folder, "crowd-" + (char)('a' + i));
            foreach (string file in Directory.GetFiles(pip, "*", SearchOption.AllDirectories))
            {
                string target = copy + file.Substring(pip.Length);
                Directory.CreateDirectory(Path.GetDirectoryName(target));
                File.Copy(file, target);
            }
            File.WriteAllText(Path.Combine(copy, "sona.json"), json.Replace("dev.sona.pip", "test.crowd." + (char)('a' + i)).Replace("\"name\": \"Pip\"", $"\"name\": \"{Names[i]}\"")
                .Replace("Onesona contributors", i % 3 == 0 ? "The Society for Improbable Animals, Marguerite Oyelaran" : "Kit").Replace("\"toggles\": {", "\"toggles\": { " + more)
                .Replace("\"pip.vrm\"", i == 5 ? "5" : "\"pip.vrm\""));
        }
        Directory.Delete(pip, true);
    }
}

/// <summary>A skeleton with Mixamo names, as in Schedule I. It rests with its arms out and is then posed.</summary>
static class Mannequin
{
    /// <param name="limbs">How long arms and legs are, 1 being usual.</param>
    public static SkinnedMeshRenderer Make(Transform root, float limbs = 1)
    {
        var bones = new List<Transform>();
        Transform Bone(string name, Transform parent, float x, float y, float z = 0)
        {
            var bone = new GameObject("mixamorig:" + name).transform;
            bone.SetParent(parent, false);
            float reach = Mathf.Max(0, Mathf.Abs(x) - 0.18f) * (limbs - 1), legs = Mathf.Min(y, 0.9f) * (limbs - 1);
            bone.position = root.TransformPoint(x + Mathf.Sign(x) * reach, y + legs, z);
            bones.Add(bone);
            return bone;
        }

        Transform hips = Bone("Hips", root, 0, 0.95f);
        Transform chest = Bone("Spine1", Bone("Spine", hips, 0, 1.05f), 0, 1.2f);
        Transform head = Bone("Head", Bone("Neck", chest, 0, 1.45f), 0, 1.55f);
        foreach ((string side, int x) in new[] { ("Left", -1), ("Right", 1) })
        {
            Transform knee = Bone(side + "Leg", Bone(side + "UpLeg", hips, x * 0.1f, 0.9f), x * 0.1f, 0.5f);
            Bone(side + "Foot", knee, x * 0.1f, 0.08f);
            Transform elbow = Bone(side + "ForeArm", Bone(side + "Arm", Bone(side + "Shoulder", chest, x * 0.05f, 1.4f), x * 0.18f, 1.4f), x * 0.45f, 1.4f);
            Bone(side + "Hand", elbow, x * 0.7f, 1.4f);
        }

        var skin = root.gameObject.AddComponent<SkinnedMeshRenderer>();
        skin.sharedMesh = new Mesh { bindposes = bones.Select(bone => bone.worldToLocalMatrix * root.localToWorldMatrix).ToArray() };
        skin.bones = bones.ToArray();

        // The right arm waves, the left one hangs, the left knee is up and the head is turned.
        void Turn(string name, float x, float y, float z) => bones.Single(bone => bone.name == "mixamorig:" + name).localRotation = Quaternion.Euler(x, y, z);
        Turn("RightArm", 0, 0, 30);
        Turn("RightForeArm", 0, 0, 60);
        Turn("LeftArm", 0, 0, 75);
        Turn("LeftUpLeg", -70, 0, 0);
        Turn("LeftLeg", 80, 0, 0);
        head.localRotation = Quaternion.Euler(0, 30, 0);
        return skin;
    }
}

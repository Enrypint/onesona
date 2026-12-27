using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using Sona.Unity;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.Rendering;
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
    bool good = true, wheel, escape, dollWanted, speaks, wheelOpen;
    readonly bool[] buttons = new bool[2];
    Vector2 push, pointer;
    float scroll;

    static string Setting(string name) => Environment.GetEnvironmentVariable("SONA_" + name);

    void Start()
    {
        Application.logMessageReceived += (_, _, kind) =>
        {
            if (kind == LogType.Exception) Application.Quit(1);
        };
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
        Add("leaving the root behind", root =>
        {
            // In BONELAB the game puts the bones into the world, and the model stays where it was.
            SkinnedMeshRenderer skin = Mannequin.Make(root);
            var skeleton = new Skeleton(root, new[] { Mannequin.Hood(root, skin), Mannequin.Lying(root, skin), skin }, followJoints: true, loose: true);
            skin.bones[0].SetPositionAndRotation(Joints * 1.4f + Vector3.up * 0.95f, Quaternion.Euler(0, 230, 0));
            return skeleton;
        }, 0, false, Joints * 4);
        // There the bones of the hands lie in the palms, but the avatar's belong to the wrists.
        Add("hands in the palms", root =>
        {
            (SkinnedMeshRenderer skin, Animator human) = Mannequin.Palms(root, Mannequin.Make(root));
            return new Skeleton(root, new[] { skin }, followJoints: true, humanoid: human, loose: true, longHands: true);
        }, 0, false, Joints * 5);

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
        Sona.Unity.Menu.More = () => new[] { new Sona.Unity.Menu.Row("Only in this game", true, _ => { }, "With words below it") };
        menu = new MenuWindow(new GameLook(new[] { GameButton() }, new Color(0.085f, 0.09f, 0.105f)), paint, 5, "bottomLeft", dollOn: true);
        menu.Spun += open => wheelOpen = open;
        (Keys.Held, Keys.Pressed, Keys.Click) = (_ => wheel, key => key == KeyCode.Escape && escape, button => buttons[button]);
        (Keys.Pointer, Keys.Scroll) = (() => pointer, () => scroll);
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
        menu.Update(new Moment { Playing = true, Player = dollWanted ? shown[player].Character : null, Mouse = push }, KeyCode.F7, KeyCode.Z, Step);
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
        CheckSizes(shown[Row + 2]);
        CheckJoints(shown[Row + 3]);
        yield return ShootDoll();
        eye.transform.position = Joints * 1.1f + new Vector3(0, 1.4f, 10);
        eye.orthographicSize = 1.8f;
        Take("joints", 1600, 800);
        ShootCorpse();
        ShootOddBodies();
        yield return ShootMuzzle();
        yield return ShootWounds();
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
        foreach (var row in Sona.Unity.Menu.Settings) Debug.Log($"row: {row.Label} = {row.Value}");
        TakeLayer("Sona Menu", "settings");
        yield return ShootZoom();
        Check("the game's sun leaves the stage out", (sun.cullingMask & 1 << 5) == 0);
        menu.Show(false);
        Check("the game's sun is as before", (sun.cullingMask & 1 << 5) != 0);
        yield return ShootWheel();
        Engine.Stop();
        Application.Quit(good ? 0 : 1);
    }

    /// <summary>What the wheel says about itself.</summary>
    static Dictionary<string, object> Wheel()
    {
        Assembly library = typeof(Look).Assembly;
        var view = (IntPtr)library.GetType("Sona.Unity.Native").GetMethod("sona_wheel_view").Invoke(null, null);
        return (Dictionary<string, object>)library.GetType("Sona.Unity.Json").GetMethod("Parse").Invoke(null, new object[] { Marshal.PtrToStringUTF8(view) });
    }

    /// <summary>Moves the mouse to the first place of this kind, or to the one with this name.</summary>
    IEnumerator Point(string to)
    {
        var places = ((List<object>)Wheel()["places"]).Cast<Dictionary<string, object>>().ToList();
        int place = places.FindIndex(one => (string)one["kind"] == to || one.TryGetValue("name", out object name) && (string)name == to);
        float angle = place * 2 * Mathf.PI / places.Count;
        push = new Vector2(Mathf.Sin(angle), Mathf.Cos(angle)) * Screen.height;
        yield return null;
        push = Vector2.zero;
        yield return null;
    }

    IEnumerator Click(int button)
    {
        buttons[button] = true;
        yield return null;
        buttons[button] = false;
        yield return null;
        yield return null;
    }

    IEnumerator Tap()
    {
        wheel = true;
        yield return null;
        wheel = false;
        yield return null;
    }

    /// <summary>Everything that a player can do with the wheel.</summary>
    IEnumerator ShootWheel()
    {
        bool IsOn(string toggle) => Engine.State.Toggles.Single(one => one.Name == toggle).On;
        IEnumerator Settled(string name)
        {
            for (int i = 0; i < Settle; i++) yield return null;
            TakeLayer("Sona Wheel", name);
        }

        bool before = IsOn("Scarf");
        wheel = true;
        yield return null;
        yield return Point("Scarf");
        yield return Settled("wheel-held");
        Check("the mouse belongs to the open wheel", wheelOpen);
        wheel = false;
        yield return null;
        yield return null;
        Check("letting go switches what is pointed at and closes the wheel", IsOn("Scarf") != before && !wheelOpen && GameObject.Find("Sona Wheel") == null);

        yield return Tap();
        Check("a short press keeps the wheel open", wheelOpen);
        foreach (string toggle in new[] { "Scarf", "Red jacket" })
        {
            before = IsOn(toggle);
            yield return Point(toggle);
            yield return Click(0);
            Check($"a click switches {toggle}, and the wheel stays", IsOn(toggle) != before && wheelOpen);
        }
        yield return Settled("wheel-open");
        yield return Click(1);
        Check("a right click closes the wheel", !wheelOpen);

        yield return Tap();
        if (Setting("CROWD") != null)
        {
            yield return Point("group");
            yield return Settled("wheel-groups");
            yield return Click(0);
            yield return Point("Umbrella");
            yield return Settled("wheel-group");
            Check("a group opens inside", Wheel()["title"] != null);
            yield return Click(1);
            Check("a right click leaves it", Wheel()["title"] == null && wheelOpen);
            scroll = -1;
            yield return null;
            scroll = 0;
            yield return null;
            Check("the wheel of the mouse turns pages", (double)Wheel()["page"] == 2);
        }
        yield return Point("reactions");
        yield return Click(0);
        yield return Point("Victory");
        yield return Settled("wheel-reactions");
        yield return Click(0);
        Check("a reaction leaves the wheel open", wheelOpen);
        escape = true;
        yield return null;
        escape = false;
        Check("Escape closes the wheel", !wheelOpen);
        yield return Tap();
        yield return Tap();
        Check("the key closes a wheel that stayed", !wheelOpen);
    }

    /// <summary>The wheel of the mouse on the face of the avatar in the menu.</summary>
    IEnumerator ShootZoom()
    {
        RectTransform picture = GameObject.Find("Sona Menu").GetComponentsInChildren<RawImage>().Single().rectTransform;
        pointer = picture.TransformPoint(new Vector2(picture.rect.center.x, Mathf.Lerp(picture.rect.yMin, picture.rect.yMax, 0.78f)));
        scroll = 1;
        for (int i = 0; i < 7; i++) yield return null;
        scroll = 0;
        yield return null;
        TakeLayer("Sona Menu", "zoom");
        scroll = -1;
        for (int i = 0; i < 9; i++) yield return null;
        scroll = 0;
        yield return null;
        TakeLayer("Sona Menu", "zoomed-out");
    }

    /// <summary>Holes and cuts, seen from near while somebody stands, runs and is hit from behind.</summary>
    IEnumerator ShootWounds()
    {
        const float close = 0.62f;
        int Red(Texture2D picture) => picture.GetPixels32().Count(pixel => pixel.r > 60 && pixel.g < 45 && pixel.r > pixel.g * 2 && pixel.r > pixel.b * 2);
        (Vector3 place, float size) = (eye.transform.position, eye.orthographicSize);
        Texture2D Look(string who, string name, int side = 1)
        {
            (eye.orthographicSize, sun.transform.rotation) = (close, Quaternion.Euler(40, side > 0 ? 160 : -20, 0));
            eye.transform.SetPositionAndRotation(GameObject.Find(who).transform.position + new Vector3(0, 0.6f, 10 * side), Quaternion.Euler(0, side > 0 ? 180 : 0, 0));
            return Take(name, 700, 900);
        }

        var wounds = new Wounds();
        string[] who = { "standing", "running", "copying a humanoid" };
        Character[] people = who.Select(name => shown.Single(one => one.Name == name).Character).ToArray();
        foreach (Character one in people) one.Wounds = wounds;
        Transform standing = GameObject.Find(who[0]).transform;
        // How high is a part of the avatar's height.
        void Hit(float x, float high, float size, bool cut, float from = 1) =>
            people[0].Hit(standing.position + new Vector3(x, high * people[0].Height, 0.2f * from), new Vector3(0.1f, 0, -from), size, cut);
        for (int i = 0; i < 3; i++) yield return null;
        int whole = Red(Look(who[0], "wounds-none")), wholeBack = Red(Look(who[0], "wounds-none-back", -1));
        Hit(-0.05f, 0.3f, 0.05f, false);
        yield return null;
        var clock = System.Diagnostics.Stopwatch.StartNew();
        people[0].Update(Step);
        double usual = clock.Elapsed.TotalMilliseconds;
        Hit(0.12f, 0.55f, 0.05f, false);
        clock.Restart();
        people[0].Update(Step);
        Debug.Log($"check: a hit takes {clock.Elapsed.TotalMilliseconds - usual:F1} ms: yes");
        Hit(0.1f, 0.38f, 0.06f, true);
        Hit(-0.08f, 0.14f, 0.05f, true);
        Hit(0, 0.33f, 0.06f, false, from: -1);
        for (int i = 0; i < 20; i++) yield return null;

        int[] red = who.Select(name => Red(Look(name, "wounds-" + name.Split(' ')[0])) - whole).ToArray();
        Check($"everybody who shows this person bleeds ({string.Join(", ", red)})", red.All(count => count > 200));
        int behind = Red(Look(who[0], "wounds-back", -1)) - wholeBack;
        Check($"also on the back ({behind})", behind > 200);

        Engine.Set(Engine.State.Toggles.Single(one => one.Name == "Jacket"), false);
        yield return null;
        yield return null;
        int without = Red(Look(who[0], "wounds-without-jacket")) - whole;
        Check($"what went through the jacket is on the skin, too ({without})", without > 200);
        Engine.Set(Engine.State.Toggles.Single(one => one.Name == "Jacket"), true);
        wounds.Clear();
        yield return null;
        yield return null;
        int healed = Red(Look(who[0], "wounds-none")) - whole;
        Check($"wounds heal ({healed})", Mathf.Abs(healed) < 100);
        foreach (Character one in people) one.Wounds = null;
        (eye.transform.position, eye.orthographicSize) = (place, size);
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
        yield return Pose(Row + 2);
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

    /// <summary>What the player sees of their own face.</summary>
    IEnumerator ShootMuzzle()
    {
        Vector3 place = Joints + new Vector3(0, 0, 90);
        var root = new GameObject("Muzzle").transform;
        root.SetPositionAndRotation(place, Quaternion.Euler(0, 40, 0));
        var body = new Skeleton(root, new[] { Mannequin.Make(root) }, followJoints: true);
        // The camera of a headset hangs on something that games turn and resize.
        Transform play = new GameObject("Play space").transform;
        (play.position, play.localScale) = (place + Vector3.up * 1.6f, Vector3.one * 1.3f);
        var view = new GameObject("Headset").AddComponent<Camera>();
        view.transform.SetParent(play, false);
        view.transform.localRotation = Quaternion.Euler(20, 200, 5);
        (view.fieldOfView, view.nearClipPlane, view.clearFlags, view.backgroundColor) = (90, 0.01f, CameraClearFlags.SolidColor, eye.backgroundColor);
        Character muzzle = Character.Me(body, paint);
        shown.ForEach(one => one.Character.Visible = false);
        shown.ForEach(one => one.Character.Update(0));
        Camera usual = eye;
        eye = view;
        float last = 0;
        foreach (float below in new[] { 32f, 24, 16 })
        {
            muzzle.LookOver = (view.transform, below);
            muzzle.Shadows = ShadowCastingMode.Off;
            for (int i = 0; i < 10; i++) muzzle.Update(Step);
            // The headset moves again before it draws.
            view.transform.localRotation *= Quaternion.Euler(3, 5, 0);
            Texture2D picture = Take($"muzzle-{below}", 600, 600);
            // Something else can be far away above the horizon.
            Color32[] pixels = picture.GetPixels32();
            int top = Enumerable.Range(0, 300).LastOrDefault(y => Enumerable.Range(0, 600).Any(x => Seen(pixels[y * 600 + x])));
            float angle = Mathf.Atan2(300 - top, 300) * 57.29578f, share = (float)pixels.Take(pixels.Length / 2).Count(Seen) / pixels.Length;
            Check($"the muzzle begins {angle:F0} degrees below the middle, not {below}, and covers {share:P0}", Mathf.Abs(angle - below) < 3 && share > last && share < 0.25f);
            last = share;
        }
        Destroy(play.gameObject);
        yield return null;
        muzzle.Update(Step);
        muzzle.Dispose();
        eye = usual;
        shown.ForEach(one => one.Character.Visible = true);

        bool Seen(Color32 pixel) => Mathf.Abs(pixel.r - eye.backgroundColor.r * 255) + Mathf.Abs(pixel.b - eye.backgroundColor.b * 255) > 12;
    }

    /// <summary>The game can change the size of a body at any time.</summary>
    void CheckSizes((string Name, Character Character) one)
    {
        Transform root = GameObject.Find(one.Name).transform, hips = root.GetComponent<SkinnedMeshRenderer>().bones[0];
        foreach (float size in new[] { 1.4f, 0.6f, 1 })
        {
            root.localScale = Vector3.one * size;
            hips.position = new Vector3(hips.position.x, 0.95f * size, hips.position.z);
            for (int i = 0; i < 30; i++) one.Character.Update(Step);
            CheckJoints(one);
            float foot = one.Character.Find(Bone.RightFoot).Value.GetColumn(3).y / size;
            Check($"at {size:P0} the avatar is {one.Character.Height:F2} m high", Mathf.Abs(one.Character.Height / size - shown[Row].Character.Height) < 0.05f && Mathf.Abs(foot - 0.08f) < 0.03f);
        }
        // A mirror in the game shows a second body, which something around it turns inside out.
        Transform glass = new GameObject("Glass").transform;
        glass.SetPositionAndRotation(root.position, Quaternion.Euler(0, 35, 0));
        root.SetParent(glass, true);
        glass.localScale = new Vector3(1, 1, -1);
        for (int i = 0; i < 30; i++) one.Character.Update(Step);
        CheckJoints(one);
        T Inner<T>(string name) => (T)typeof(Character).GetProperty(name, BindingFlags.NonPublic | BindingFlags.Instance).GetValue(one.Character);
        Matrix4x4 drawn = Inner<MeshRenderer[]>("Renderers")[0].transform.localToWorldMatrix, wanted = Inner<Matrix4x4>("Place");
        float off = Enumerable.Range(0, 16).Max(i => Mathf.Abs(drawn[i] - wanted[i]));
        Check($"the mirrored avatar is drawn where its joints are ({off:F3} off)", off < 0.001f);
        glass.localScale = Vector3.one;
        root.SetParent(null, true);
        for (int i = 0; i < 30; i++) one.Character.Update(Step);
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
            preview.Drag(picture, from, false, 0);
            preview.Drag(picture, from, true, 0);
            preview.Drag(picture, from + Vector2.right * (picture.TransformPoint(50, 0, 0).x - picture.TransformPoint(0, 0, 0).x), true, 0);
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

/// <summary>Twelve avatars with long names and fifteen toggles each, some of them in groups, made from the one in the folder. One of them is broken.</summary>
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
        string more = string.Concat(Toggles.Select((name, i) => $"\"{name}\": {{ \"group\": \"{(i < 4 ? "Everyday things" : i < 6 ? "Gloves" : "")}\", \"shapes\": {{ \"happy\": 0 }} }}, "));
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
                .Replace("Onesona", i % 3 == 0 ? "The Society for Improbable Animals, Marguerite Oyelaran" : "Kit").Replace("\"toggles\": {", "\"toggles\": { " + more)
                .Replace("\"pip.vrm\"", i == 5 ? "5" : "\"pip.vrm\""));
        }
        Directory.Delete(pip, true);
    }
}

/// <summary>A skeleton with Mixamo names, as in Schedule I. It rests with its arms out and is then posed.</summary>
static class Mannequin
{
    /// <summary>Has all the bones of a body, as in BONELAB, but knows only where the head is.</summary>
    public static SkinnedMeshRenderer Hood(Transform root, SkinnedMeshRenderer body) => Another(root, body, "Hood", Quaternion.identity,
        (bone, bind) => bone.name is "mixamorig:Neck" or "mixamorig:Head" ? bind : Matrix4x4.identity);

    /// <summary>The same body with a bone more in each palm, which Unity takes for the hand.</summary>
    public static (SkinnedMeshRenderer, Animator) Palms(Transform root, SkinnedMeshRenderer body)
    {
        List<Transform> bones = body.bones.ToList();
        List<Matrix4x4> binds = body.sharedMesh.bindposes.ToList();
        foreach ((string side, int x) in new[] { ("Left", -1), ("Right", 1) })
        {
            int wrist = bones.FindIndex(bone => bone.name == $"mixamorig:{side}Hand");
            Transform palm = new GameObject(side + "Palm").transform;
            palm.SetParent(bones[wrist], false);
            palm.localPosition = Vector3.right * x * 0.06f;
            bones.Add(palm);
            binds.Add(Matrix4x4.Translate(-palm.localPosition) * binds[wrist]);
        }
        var skin = new GameObject("Palms").AddComponent<SkinnedMeshRenderer>();
        skin.transform.SetParent(root, false);
        skin.sharedMesh = new Mesh { bindposes = binds.ToArray() };
        skin.bones = bones.ToArray();

        var names = new Dictionary<string, string> { ["Hips"] = "Hips", ["Spine"] = "Spine", ["Chest"] = "Spine1", ["Neck"] = "Neck", ["Head"] = "Head" };
        foreach (string side in new[] { "Left", "Right" })
        {
            foreach ((string part, string own) in new[] { ("UpperLeg", "UpLeg"), ("LowerLeg", "Leg"), ("Foot", "Foot"), ("Shoulder", "Shoulder"), ("UpperArm", "Arm"), ("LowerArm", "ForeArm") })
            {
                names[side + part] = side + own;
            }
        }
        HumanBone Named(string name, string own) => new() { humanName = name, boneName = own, limit = new HumanLimit { useDefaultValues = true } };
        SkeletonBone Rest(Transform bone) => new() { name = bone.name, position = bone == root ? Vector3.zero : bone.localPosition, rotation = Quaternion.identity, scale = Vector3.one };
        var human = root.gameObject.AddComponent<Animator>();
        human.avatar = AvatarBuilder.BuildHumanAvatar(root.gameObject, new HumanDescription
        {
            human = names.Select(pair => Named(pair.Key, "mixamorig:" + pair.Value)).Append(Named("LeftHand", "LeftPalm")).Append(Named("RightHand", "RightPalm")).ToArray(),
            skeleton = bones.Prepend(root).Select(Rest).ToArray(),
            upperArmTwist = 0.5f, lowerArmTwist = 0.5f, upperLegTwist = 0.5f, lowerLegTwist = 0.5f, armStretch = 0.05f, legStretch = 0.05f,
        });
        return (skin, human);
    }

    /// <summary>Lies on its back until the bones lift it.</summary>
    public static SkinnedMeshRenderer Lying(Transform root, SkinnedMeshRenderer body) => Another(root, body, "Lying", Quaternion.Euler(-90, 0, 0), (_, bind) => bind);

    static SkinnedMeshRenderer Another(Transform root, SkinnedMeshRenderer body, string name, Quaternion turn, Func<Transform, Matrix4x4, Matrix4x4> bind)
    {
        var skin = new GameObject(name).AddComponent<SkinnedMeshRenderer>();
        skin.transform.SetParent(root, false);
        skin.transform.localRotation = turn;
        skin.sharedMesh = new Mesh { bindposes = body.bones.Zip(body.sharedMesh.bindposes, bind).ToArray() };
        skin.bones = body.bones;
        return skin;
    }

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

using System;
using System.Collections.Generic;
using System.Linq;
using Il2CppScheduleOne.PlayerScripts;
using Il2CppScheduleOne.UI.MainMenu;
using Sona.Unity;
using UnityEngine;
using Avatar = Il2CppScheduleOne.AvatarFramework.Avatar;
using Object = UnityEngine.Object;

namespace Sona.ScheduleOne;

/// <summary>Knows who wears an avatar: every player, the arms the player sees of himself, and the figure in the main menu.</summary>
static class People
{
    const string MenuScene = "Menu";

    static readonly Dictionary<int, Person> Players = new();
    static Person? arms, figure;
    static Paint? paint;
    static bool online;

    /// <summary>The player's whole body. In first person the game draws it, too, on a layer that the player's camera leaves out.</summary>
    public static Character? Me { get; private set; }

    public static Paint Paint => paint ??= MakePaint();

    public static void EnterScene(string name)
    {
        MainMenuRig? rig = name == MenuScene ? Object.FindObjectOfType<MainMenuRig>() : null;
        figure?.Leave();
        figure = rig == null ? null : new Person(rig!.Avatar, Character.Me);
    }

    public static void Update(float seconds)
    {
        Player me = Player.Local;
        var here = new HashSet<int>();
        for (int i = 0; me != null && i < Player.PlayerList.Count; i++)
        {
            Player player = Player.PlayerList[i];
            int key = player.GetInstanceID();
            here.Add(key);
            if (!Players.TryGetValue(key, out Person? person))
            {
                string? id = player == me ? null : SteamId(player);
                if (player != me && id == null) continue;
                Players[key] = person = new Person(player.Avatar, id == null ? Character.Me : (skeleton, paint) => Character.Player(id, skeleton, paint));
            }
            person.Update(seconds);
        }
        foreach (int key in Players.Keys.Where(key => !here.Contains(key)).ToList())
        {
            Players[key].Leave();
            Players.Remove(key);
        }

        UpdateArms(me, seconds);
        figure?.Update(seconds);
        Me = me != null && Players.TryGetValue(me.GetInstanceID(), out Person? body) ? body.Character : null;
        if (Me != null) Events.Watch(me!, Me);
        GoOnline(me);
    }

    /// <summary>In first person the game draws a second body, of which the camera sees only the arms.</summary>
    static void UpdateArms(Player? me, float seconds)
    {
        if (me == null)
        {
            arms?.Leave();
            arms = null;
            return;
        }
        if (arms == null)
        {
            ViewmodelAvatar model = Object.FindObjectOfType<ViewmodelAvatar>(true);
            if (model == null) return;
            arms = new Person(model.Avatar, Character.Me, model);
        }
        arms.Update(seconds);
    }

    static void GoOnline(Player? me)
    {
        string? id = me == null ? null : SteamId(me!);
        if (online == (id != null)) return;
        online = id != null;
        if (online) Engine.Join(id!);
        else Engine.Leave();
    }

    /// <summary>The game copies every player's Steam id to all computers shortly after the player appears. Without Steam it stays "0".</summary>
    static string? SteamId(Player player) => ulong.TryParse(player.PlayerCode, out ulong id) && id != 0 ? id.ToString() : null;

    static Paint MakePaint()
    {
        Material Lit()
        {
            var material = new Material(Shader.Find("Universal Render Pipeline/Lit")) { hideFlags = HideFlags.DontUnloadUnusedAsset };
            material.SetFloat("_Smoothness", 0.1f);
            return material;
        }

        Material cutout = Lit();
        cutout.SetFloat("_AlphaClip", 1);
        cutout.EnableKeyword("_ALPHATEST_ON");
        cutout.renderQueue = 2450;
        return new Paint { Opaque = Lit(), Cutout = cutout, Texture = "_BaseMap", Color = "_BaseColor" };
    }

    /// <summary>One body of the game and the avatar in its place.</summary>
    sealed class Person
    {
        /// <summary>The game changes clothes by making new objects, without saying so.</summary>
        const float LookAgain = 0.5f;

        readonly Avatar avatar;
        readonly Func<Skeleton, Paint, Character> enter;
        readonly ViewmodelAvatar? firstPerson;
        /// <summary>The game moves its body between layers to hide it from the player who wears it. The avatar follows.</summary>
        GameObject? skin;
        float lookIn;

        public Character? Character { get; private set; }

        public Person(Avatar avatar, Func<Skeleton, Paint, Character> enter, ViewmodelAvatar? firstPerson = null)
        {
            this.avatar = avatar;
            this.enter = enter;
            this.firstPerson = firstPerson;
        }

        public void Update(float seconds)
        {
            if (avatar == null) return;
            lookIn -= seconds;
            if (lookIn <= 0)
            {
                lookIn = LookAgain;
                Look();
            }
            if (Character == null) return;
            if (skin != null) Character.Layer = skin.layer;
            Character.Visible = firstPerson == null ? !avatar.IsCulled && avatar.BodyContainer.gameObject.activeInHierarchy : firstPerson.IsVisible;
            Character.Update(seconds);
        }

        public void Leave() => Character?.Dispose();

        void Look()
        {
            // What the hands hold hangs below the body, too, but stays visible.
            Transform[] held = firstPerson == null
                ? new[] { avatar.LeftHandContainer, avatar.RightHandContainer }
                : new[] { avatar.LeftHandContainer, avatar.RightHandContainer, firstPerson.RightHandContainer };
            Renderer[] renderers = avatar.BodyContainer.GetComponentsInChildren<Renderer>(true)
                .Where(renderer => !held.Any(hand => hand != null && renderer.transform.IsChildOf(hand))).ToArray();
            SkinnedMeshRenderer[] skins = avatar.BodyContainer.GetComponentsInChildren<SkinnedMeshRenderer>(true).Where(one => one.sharedMesh != null).ToArray();
            if (skins.Length == 0) return;
            skin = skins[0].gameObject;
            Character ??= Enter(skins);
            Character.Originals = renderers;
        }

        Character Enter(SkinnedMeshRenderer[] skins)
        {
            Character character = enter(new Skeleton(avatar.transform, skins, followJoints: firstPerson != null), Paint);
            if (firstPerson != null)
            {
                character.View = View.Arms;
                return character;
            }
            if (avatar.LeftHandContainer != null) character.Carry(Bone.LeftHand, avatar.LeftHandContainer);
            if (avatar.RightHandContainer != null) character.Carry(Bone.RightHand, avatar.RightHandContainer);
            return character;
        }
    }
}

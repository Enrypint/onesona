using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.Rendering;

namespace Sona.Unity;

/// <summary>Somebody who can wear an avatar: the player, another player, an NPC or a preview.</summary>
public sealed unsafe class Character : IDisposable
{
    static readonly List<Character> All = new();

    readonly uint id;
    readonly Skeleton skeleton;
    readonly AvatarMesh mesh;
    readonly List<(Bone Hand, Transform Socket, Vector3 Place)> sockets = new();
    Renderer[] originals = new Renderer[0];

    /// <summary>What the camera should see of the avatar.</summary>
    public View View = View.Full;
    public int Layer;
    /// <summary>With <see cref="ShadowCastingMode.ShadowsOnly"/> the avatar itself is invisible.</summary>
    public ShadowCastingMode Shadows = ShadowCastingMode.On;
    /// <summary>Set to false while the game itself does not show the character.</summary>
    public bool Visible = true;

    Character(uint kind, string? name, Skeleton skeleton, Paint paint)
    {
        this.skeleton = skeleton;
        id = Native.sona_add(skeleton.Rig, kind, name);
        mesh = new AvatarMesh(paint);
        All.Add(this);
    }

    /// <summary>The player on this computer. Several of them can exist, for example a body and the arms in front of the camera.</summary>
    public static Character Me(Skeleton skeleton, Paint paint) => new(0, null, skeleton, paint);

    /// <summary>Another player. <paramref name="id"/> is what that player passes to <see cref="Engine.Join"/>.</summary>
    public static Character Player(string id, Skeleton skeleton, Paint paint) => new(1, id, skeleton, paint);

    /// <summary>Anything that wears the avatar with this id, whatever the player wears.</summary>
    public static Character Wearing(string avatar, Skeleton skeleton, Paint paint) => new(2, avatar, skeleton, paint);

    /// <summary>True while an avatar is drawn instead of <see cref="Originals"/>.</summary>
    public bool Dressed { get; private set; }

    internal float Top => mesh.Top;

    internal MeshRenderer Renderer => mesh.Renderer;

    internal Matrix4x4 Place => skeleton.Place;

    /// <summary>The avatar and what hangs on its hands, see <see cref="Carry"/>.</summary>
    internal IEnumerable<MeshRenderer> Shown =>
        sockets.Where(one => one.Socket != null).SelectMany(one => one.Socket.GetComponentsInChildren<MeshRenderer>(false)).Where(one => one.enabled).Prepend(mesh.Renderer);

    /// <summary>Wears these toggles, one bit each, without saving or telling anybody.</summary>
    internal void TryOn(ulong toggles) => Native.sona_try_on(id, toggles);

    /// <summary>True when the game has destroyed the character. Dispose it then.</summary>
    public bool Gone => skeleton.Gone;

    /// <summary>The game's own renderers, which disappear while an avatar is worn.</summary>
    public Renderer[] Originals
    {
        set
        {
            Hide(false);
            originals = value;
            Hide(Dressed);
        }
    }

    /// <summary>Poses and draws the avatar. Call once per frame.</summary>
    public void Update(float seconds)
    {
        if (Gone) return;
        Matrix4x4* pose = stackalloc Matrix4x4[Native.Bones];
        Matrix4x4 stand = skeleton.Place;
        Native.Frame* frame = Native.sona_pose(id, skeleton.Read(pose) ? pose : null, &stand, seconds);
        if (Dressed != (frame != null))
        {
            Dressed = frame != null;
            Hide(Dressed);
        }
        mesh.Visible = Dressed && Visible;
        if (mesh.Visible) mesh.Draw(id, frame, View, Layer, Shadows, stand);
        foreach ((Bone hand, Transform socket, Vector3 place) in sockets)
        {
            socket.localPosition = place;
            if (Find(hand) is { } own) socket.position += (Vector3)own.GetColumn(3) - skeleton.Find(hand);
        }
    }

    /// <summary>Moves what hangs on <paramref name="socket"/>, a child of the game's hand, to the hand of the avatar.</summary>
    public void Carry(Bone hand, Transform socket)
    {
        if (skeleton.Has(hand)) sockets.Add((hand, socket, socket.localPosition));
    }

    /// <summary>What a character without human bones does: it stands, walks or runs at this many metres per second, or falls.</summary>
    public void Move(float speed, bool airborne) => Native.sona_stance(id, speed, airborne);

    /// <summary>For events <paramref name="value"/> is the strength, damage being a share of full health. For states it is 1 or 0.</summary>
    public void Report(Trigger trigger, float value = 1) => Native.sona_trigger(id, trigger, value);

    public void Report(Trigger state, bool on) => Native.sona_trigger(id, state, on ? 1 : 0);

    /// <summary>Where a bone of the avatar is in the world, turned as far as it turned from the rest pose. Null without an avatar.</summary>
    public Matrix4x4? Find(Bone bone)
    {
        Matrix4x4 place;
        return Dressed && Native.sona_bone(id, bone, &place) ? skeleton.Place * place : null;
    }

    public void Dispose()
    {
        if (!All.Remove(this)) return;
        Hide(false);
        foreach ((_, Transform socket, Vector3 place) in sockets)
        {
            if (socket != null) socket.localPosition = place;
        }
        Native.sona_remove(id);
        mesh.Dispose();
    }

    internal static void RemoveAll() => All.ToList().ForEach(character => character.Dispose());

    void Hide(bool hidden)
    {
        foreach (Renderer original in originals)
        {
            if (original != null) original.forceRenderingOff = hidden;
        }
    }
}

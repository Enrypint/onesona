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
    const float LowHealth = 0.25f, VoiceMemory = 3;
    /// <summary>In metres per second. Faster than that nobody walks, the game has put them somewhere else.</summary>
    const float TooFast = 15, Steadiness = 10;

    static readonly List<Renderer> Found = new();
    static readonly List<MeshRenderer> Parts = new();

    Renderer[] originals = new Renderer[0];
    GameObject? replaced;
    Predicate<Renderer>? stays;
    float health, usualVoice, speed;
    Vector3 lastPlace;
    bool alive;

    /// <summary>What the camera should see of the avatar.</summary>
    public View View = View.Full;
    /// <summary>Only the head is left, and it lies here.</summary>
    public Transform? HeadAt;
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

    /// <summary>Changes when the avatar gets other materials.</summary>
    internal int Outfit => mesh.Changes;

    internal Matrix4x4 Place => skeleton.Place;

    /// <summary>Something in the hands that does not hang on them, see <see cref="Carry"/>: the game keeps it at one place, for example in
    /// front of the camera, and it belongs at another, the hand of the body. For the <see cref="Doll"/>.</summary>
    public (GameObject Thing, Transform At, Transform Hand)? Held;

    /// <summary>Lists the avatar and what its hands hold, each with its place.</summary>
    internal void Collect(List<(MeshRenderer, Matrix4x4)> shown)
    {
        shown.Clear();
        shown.Add((mesh.Renderer, mesh.Renderer.transform.localToWorldMatrix));
        foreach ((_, Transform socket, _) in sockets)
        {
            if (socket != null) Collect(shown, socket.gameObject, Matrix4x4.identity);
        }
        if (Held is { } held && held.Thing != null) Collect(shown, held.Thing, held.Hand.localToWorldMatrix * held.At.worldToLocalMatrix);
    }

    static void Collect(List<(MeshRenderer, Matrix4x4)> shown, GameObject thing, Matrix4x4 way)
    {
        Below(thing, false, Parts);
        foreach (MeshRenderer part in Parts)
        {
            if (part.enabled) shown.Add((part, way * part.transform.localToWorldMatrix));
        }
    }

    /// <summary>Unity's way to do this without garbage only takes lists that games compiled with IL2CPP have for themselves.</summary>
    static void Below<T>(GameObject thing, bool alsoHidden, List<T> found) where T : Component
    {
#if NETSTANDARD
        thing.GetComponentsInChildren(alsoHidden, found);
#else
        found.Clear();
        found.AddRange(thing.GetComponentsInChildren<T>(alsoHidden));
#endif
    }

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

    /// <summary>The same for everything below <paramref name="body"/>, also what the game puts there later, except what
    /// <paramref name="stays"/>.</summary>
    public void Replace(GameObject body, Predicate<Renderer>? stays = null)
    {
        Hide(false);
        (replaced, this.stays) = (body, stays);
    }

    /// <summary>For a second character that shows the players their own <paramref name="body"/> in a game that has no other arms for them. From
    /// <paramref name="inside"/> they see this one, and of the body only the shadow. Call before the body is updated.</summary>
    public void LookOut(Character body, bool inside, float seconds)
    {
        body.Shadows = inside ? ShadowCastingMode.ShadowsOnly : ShadowCastingMode.On;
        (Layer, Shadows, Visible) = (body.Layer, ShadowCastingMode.Off, inside && body.Visible);
        Update(seconds);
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
        else if (Dressed && replaced != null)
        {
            Hide(true);
        }
        mesh.Visible = Dressed && Visible;
        Matrix4x4 head;
        if (HeadAt != null && Native.sona_bone(id, Bone.Head, &head)) stand = Matrix4x4.TRS(HeadAt.position, HeadAt.rotation, Vector3.one) * head.inverse;
        if (mesh.Visible) mesh.Draw(id, frame, HeadAt == null ? View : View.Head, Layer, Shadows, stand);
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

    /// <summary>The same for a character that the game moves around: the speed is what its root really does.</summary>
    public void Walk(bool airborne, float seconds)
    {
        Vector3 now = skeleton.Place.GetColumn(3), way = now - lastPlace;
        lastPlace = now;
        way.y = 0;
        if (seconds > 0) speed = Mathf.Lerp(speed, way.magnitude / seconds, seconds * Steadiness);
        Move(speed < TooFast ? speed : 0, airborne);
    }

    /// <summary>For events <paramref name="value"/> is the strength, damage being a share of full health. For states it is 1 or 0.</summary>
    public void Report(Trigger trigger, float value = 1) => Native.sona_trigger(id, trigger, value);

    public void Report(Trigger state, bool on) => Native.sona_trigger(id, state, on ? 1 : 0);

    /// <summary>Call every frame with the share of full health that is left. Reports damage, death and low health.</summary>
    public void Watch(float health, bool alive)
    {
        if (health < this.health) Report(Trigger.Damaged, this.health - health);
        if (this.alive && !alive) Report(Trigger.Dying);
        (this.health, this.alive) = (health, alive);
        Report(Trigger.Dead, !alive);
        Report(Trigger.LowHealth, alive && health < LowHealth);
    }

    /// <summary>Call every frame with how loud the player speaks, in the game's own measure. The mouth opens half at the loudness that this
    /// player usually has. Anything up to <paramref name="noise"/> is silence.</summary>
    public void Speak(float loudness, float noise, float seconds)
    {
        if (loudness > noise) usualVoice = usualVoice == 0 ? loudness : Mathf.Lerp(usualVoice, loudness, seconds / VoiceMemory);
        Native.sona_speak(id, loudness > noise ? Mathf.Min(Mathf.Sqrt(loudness / usualVoice) / 2, 1) : 0);
    }

    /// <summary>Call every frame to be seen by whom the game's own <paramref name="skin"/> would be, for example only as a shadow while the
    /// player looks out of its eyes.</summary>
    public void Follow(Renderer skin)
    {
        (Layer, Shadows) = (skin.gameObject.layer, skin.shadowCastingMode);
        Visible = skin.enabled && skin.gameObject.activeInHierarchy;
        mesh.Renderer.renderingLayerMask = skin.renderingLayerMask;
    }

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
        if (replaced == null) return;
        Below(replaced, true, Found);
        foreach (Renderer part in Found)
        {
            if (stays == null || !stays(part)) part.forceRenderingOff = hidden;
        }
    }
}

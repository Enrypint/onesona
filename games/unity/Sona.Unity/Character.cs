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
    readonly Paint paint;
    readonly List<(Vector3 Place, Vector3 Direction, float Size, bool Cut)> hits = new();
    readonly List<Socket> sockets = new();
    const float LowHealth = 0.25f, VoiceMemory = 3;
    /// <summary>In a radian. Some games lack Unity's own constant.</summary>
    const float Degrees = 57.29578f;
    /// <summary>In metres per second. Faster than that nobody walks, the game has put them somewhere else.</summary>
    const float TooFast = 15, Steadiness = 10;

    static readonly List<Renderer> Found = new();
    static readonly List<MeshRenderer> Parts = new();

    Renderer[] originals = new Renderer[0];
    Blood? blood;
    GameObject? replaced;
    Predicate<Renderer>? stays;
    float health, usualVoice, speed;
    Vector3 lastPlace;
    bool alive;

    /// <summary>What the camera should see of the avatar.</summary>
    public View View = View.Full;
    /// <summary>Only the head is left, and it lies here.</summary>
    public Transform? HeadAt;
    /// <summary>For the player's own muzzle: only that is left, and this camera looks over it. Its tip is so many degrees below the middle of
    /// the view.</summary>
    public (Transform Camera, float Below)? LookOver;
    public int Layer;
    /// <summary>With <see cref="ShadowCastingMode.ShadowsOnly"/> the avatar itself is invisible.</summary>
    public ShadowCastingMode Shadows = ShadowCastingMode.On;
    /// <summary>Set to false while the game itself does not show the character.</summary>
    public bool Visible = true;
    /// <summary>What the whole avatar wears instead of its own materials, such as the game's shimmer for somebody invisible.</summary>
    public Material? Disguise { set => mesh.Disguise = value; }
    /// <summary>For a game with blood. Null when the character does not bleed.</summary>
    public Wounds? Wounds;

    /// <summary>Something of the game's that goes along with a bone of the avatar.</summary>
    sealed class Socket
    {
        public Bone Bone;
        public Transform Thing = null!;
        /// <summary>Whether the hands can pass it on.</summary>
        public bool IsHeld;
        /// <summary>Where the game puts it, and where it was put instead, both next to its parent.</summary>
        public Vector3 Place, Moved;
    }

    Character(uint kind, string? name, Skeleton skeleton, Paint paint)
    {
        (this.skeleton, this.paint) = (skeleton, paint);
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

    /// <summary>What the engine said in the last <see cref="Update"/>, or null without an avatar.</summary>
    internal Native.Frame* Frame { get; private set; }

    internal uint Id => id;

    internal float Top => mesh.Top;

    /// <summary>In units of the game, from the feet to whatever is highest on the avatar.</summary>
    public float Height => mesh.Top * skeleton.Place.lossyScale.y;

    internal MeshRenderer[] Renderers => mesh.Renderers;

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
        foreach (MeshRenderer renderer in Renderers) shown.Add((renderer, renderer.transform.localToWorldMatrix));
        if (blood != null && blood.Renderer.enabled) shown.Add((blood.Renderer, blood.Renderer.transform.localToWorldMatrix));
        foreach (Socket socket in sockets)
        {
            if (socket.Thing != null) Collect(shown, socket.Thing.gameObject, Matrix4x4.identity);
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

    /// <summary>Looks as the avatar would after a click on the open wheel, without saving or telling anybody.</summary>
    internal void TryOn() => Native.sona_wheel_try_on(id);

    /// <summary>Whether the avatar has something for <see cref="LookOver"/>. Flat faces have not.</summary>
    public bool HasMuzzle
    {
        get
        {
            float* sight = stackalloc float[4];
            return Dressed && Native.sona_muzzle(id, sight);
        }
    }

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
        Frame = null;
        if (Gone || mesh.Gone) return;
        Matrix4x4* pose = stackalloc Matrix4x4[Native.Bones];
        Matrix4x4 stand = skeleton.Place;
        Native.Frame* frame = Frame = Native.sona_pose(id, skeleton.Read(pose) ? pose : null, &stand, seconds);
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
        if (LookOver is { } eyes)
        {
            float* sight = stackalloc float[4];
            if (eyes.Camera == null || !Native.sona_muzzle(id, sight) || !Native.sona_bone(id, Bone.Head, &head))
            {
                mesh.Visible = false;
                return;
            }
            Quaternion up = Quaternion.Euler(eyes.Below - sight[3] * Degrees, 0, 0);
            stand = Matrix4x4.TRS(eyes.Camera.position, eyes.Camera.rotation * up, stand.lossyScale) * Matrix4x4.Translate(-new Vector3(sight[0], sight[1], sight[2])) * head.inverse;
        }
        if (mesh.Visible) mesh.Draw(id, frame, LookOver != null ? View.Muzzle : HeadAt != null ? View.Head : View, Layer, Shadows, stand);
        // A headset moves the camera once more before it draws. What is this close to the eyes has to go along.
        mesh.Hold(LookOver?.Camera);
        if (Wounds != null) Bleed(Wounds, frame, stand);
        sockets.RemoveAll(socket => socket.Thing == null);
        foreach (Socket socket in sockets)
        {
            // Some things have joints that the game moves in every frame, others stay where we put them.
            if (socket.Thing.localPosition != socket.Moved) socket.Place = socket.Thing.localPosition;
            socket.Thing.localPosition = socket.Place;
            if (socket.IsHeld) socket.Bone = skeleton.Holder(socket.Thing, socket.Bone);
            if (Find(socket.Bone) is { } own) socket.Thing.position += (Vector3)own.GetColumn(3) - skeleton.Find(socket.Bone);
            socket.Moved = socket.Thing.localPosition;
        }
    }

    /// <summary>Leaves a wound of this <paramref name="size"/> in metres where something hit the body of the game from this
    /// <paramref name="direction"/>. Others with the same <see cref="Wounds"/> get it, too.</summary>
    public void Hit(Vector3 place, Vector3 direction, float size, bool cut) => hits.Add((place, direction.normalized, size, cut));

    void Bleed(Wounds wounds, Native.Frame* frame, Matrix4x4 stand)
    {
        if (frame != null)
        {
            wounds.Follow(frame->Model);
            Matrix4x4 into = stand.inverse;
            foreach ((Vector3 place, Vector3 direction, float size, bool cut) in hits)
            {
                wounds.Add(frame, Native.sona_model(id)->Indices, into.MultiplyPoint3x4(place), into.MultiplyVector(direction).normalized, size / stand.lossyScale.x, cut);
            }
        }
        hits.Clear();
        if (mesh.Visible && wounds.All.Count > 0) (blood ??= new Blood(paint)).Draw(wounds, frame, View, Layer, Shadows, stand);
        else if (blood != null) blood.Renderer.enabled = false;
    }

    /// <summary>Moves <paramref name="thing"/>, for example what a hand holds, as far as the bone of the avatar is from the game's.</summary>
    public void Carry(Bone bone, Transform thing)
    {
        if (!skeleton.Has(bone) || sockets.Any(socket => socket.Thing == thing)) return;
        sockets.Add(new Socket { Bone = bone, Thing = thing, Place = thing.localPosition, Moved = thing.localPosition });
    }

    /// <summary>The same for something that hangs on any bone of the game's character.</summary>
    public void Carry(Transform thing)
    {
        if (skeleton.Above(thing) is { } bone) Carry(bone, thing);
    }

    /// <summary>The same for a weapon, which goes with the hand that holds it at the moment.</summary>
    public void Hold(Transform thing)
    {
        Carry(skeleton.Holder(thing, Bone.RightHand), thing);
        if (sockets.Find(socket => socket.Thing == thing) is { } held) held.IsHeld = true;
    }

    /// <summary>The bone of the game's character on which something hangs. Null for what follows the root.</summary>
    public Bone? Above(Transform thing) => skeleton.Above(thing);

    /// <summary>What a character without human bones does: it stands, walks or runs at this many metres per second, or falls.</summary>
    public void Move(float speed, bool airborne) => Native.sona_stance(id, speed, airborne ? Native.Posture.Airborne : Native.Posture.Upright);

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

    /// <summary>Opens the mouth, from 0 to 1, until the next call.</summary>
    public void Mouth(float open) => Native.sona_speak(id, open);

    /// <summary>Says what the face shows, for as long as neither the player nor a reaction chose another one.</summary>
    public void Feel(Mood mood) => Native.sona_feel(id, mood);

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
        foreach (Socket socket in sockets)
        {
            if (socket.Thing != null) socket.Thing.localPosition = socket.Place;
        }
        Native.sona_remove(id);
        mesh.Dispose();
        blood?.Dispose();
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

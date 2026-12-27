using System;
using System.Collections.Generic;
using System.Linq;
using Sona.Unity;
using UnityEngine;
using Object = UnityEngine.Object;

namespace Sona.CasualtiesUnknown;

/// <summary>The player's body, and the avatar whose limbs take the place of its own. Wounds, bandages, clothes and what the hands hold stay the
/// game's.</summary>
sealed class Wearer : IDisposable
{
    /// <summary>A limb of the game and the picture that it shows.</summary>
    sealed class Part
    {
        public readonly Transform Place;
        public readonly Limb? Limb;
        public readonly SpriteRenderer Renderer;
        public readonly Cutout.Piece Piece;
        /// <summary>Where it hangs on the limb before it, and where on that one.</summary>
        public readonly Vector2 Anchor, Holder;
        Sprite? own, shown;
        /// <summary>The sum of its skin and its muscles.</summary>
        float health;

        public Part(Transform place, Cutout.Piece piece)
        {
            (Place, Piece) = (place, piece);
            Limb = place.GetComponent<Limb>();
            Renderer = place.GetComponent<SpriteRenderer>();
            own = Renderer.sprite;
            var joint = place.GetComponent<HingeJoint2D>();
            if (joint != null) (Anchor, Holder) = (joint.anchor, joint.connectedAnchor);
        }

        public float Bottom => own == null ? 0 : own.bounds.min.y;

        /// <summary>How much it lost since the last time.</summary>
        public float Hurt()
        {
            if (Limb == null) return 0;
            float before = health;
            health = Limb.skinHealth + Limb.muscleHealth;
            return Mathf.Max(before - health, 0);
        }

        /// <summary>The game paints an artificial limb over its own picture. That one stays.</summary>
        public void Show(bool dressed)
        {
            bool ours = dressed && Limb is not { prostheticInfo: { hasProsthetic: true } };
            if (Renderer.sprite != shown) own = Renderer.sprite;
            shown = ours && Piece.Picture != null ? Piece.Picture : own;
            Renderer.sprite = shown;
            Renderer.forceRenderingOff = ours && Piece.Picture == null;
        }
    }

    /// <summary>Where a limb is, seen from the body: X goes forward. Its angle is in degrees.</summary>
    readonly struct Pose
    {
        public readonly Vector2 Middle;
        public readonly float Angle;

        public Pose(Vector2 middle, float angle) => (Middle, Angle) = (middle, angle);

        public Vector2 this[Vector2 point] => Middle + Turn(point, Angle);
    }

    /// <summary>The game turns the feet of somebody who stands by this much, in degrees.</summary>
    const float Stand = 38;
    /// <summary>How far the shin of the game's animal feet leans forward then, as a tangent.</summary>
    const float Lean = 0.34f;
    /// <summary>The game's body walks on its toes with bent legs. A leg that stands on its whole foot is this much shorter, its ankle is at this
    /// share of its height, and its knee in the middle.</summary>
    const float Shorter = 0.88f, Ankle = 0.105f;
    /// <summary>From the hips to the neck and the ground, in metres. Only how things swing depends on it.</summary>
    const float Height = 1.5f;
    /// <summary>In shares of the trunk's length. In a flat game this only says what is in front of what.</summary>
    const float Shoulders = 0.36f, Hips = 0.18f;
    /// <summary>A scratch or a wound that gets worse by itself is nothing to cry about.</summary>
    const float Scratch = 10, Worst = 200;
    /// <summary>What the pictures of eyes in the game's own list show, in its order: open, half shut, shut, scared, in panic, sad, happy and
    /// focused.</summary>
    static readonly Mood[] Moods = { Mood.Calm, Mood.Tired, Mood.Asleep, Mood.Scared, Mood.Scared, Mood.Sad, Mood.Happy, Mood.Focused };
    /// <summary>How far the head goes back for an open mouth, in degrees, and how fast.</summary>
    const float Throw = 16, Haste = 25;
    /// <summary>In seconds. Eyes that shut for a shorter time only blink, and avatars do that by themselves.</summary>
    const float Blink = 0.2f;
    /// <summary>The game writes this many letters in a second, and loudness goes up and down with this many syllables.</summary>
    const float Letters = 18, Syllables = 5;

    /// <summary>The game shows the right side of everybody, so what it calls F for front is on the right.</summary>
    static readonly (string Name, int Sign, Bone UpperArm, Bone LowerArm, Bone Hand, Bone UpperLeg, Bone LowerLeg, Bone Foot, Bone Toes, Bone FirstFinger, Bone LastFinger)[] Sides =
    {
        ("F", 1, Bone.RightUpperArm, Bone.RightLowerArm, Bone.RightHand, Bone.RightUpperLeg, Bone.RightLowerLeg, Bone.RightFoot, Bone.RightToes, Bone.RightThumbMetacarpal, Bone.RightLittleDistal),
        ("B", -1, Bone.LeftUpperArm, Bone.LeftLowerArm, Bone.LeftHand, Bone.LeftUpperLeg, Bone.LeftLowerLeg, Bone.LeftFoot, Bone.LeftToes, Bone.LeftThumbMetacarpal, Bone.LeftLittleDistal),
    };
    static Wearer? current;

    readonly GameObject stand = new("Sona Pose");
    readonly Dictionary<string, Part> parts = new();
    readonly Part? tail;
    readonly Dictionary<Bone, Transform> joints = new();
    readonly Dictionary<string, Pose> now = new();
    readonly SpriteRenderer[] face;
    readonly FacialExpression? look;
    readonly Character character;
    readonly Cutout cutout;
    readonly float thigh, shin, ground, trunk;
    /// <summary>Where the avatar's ankle is on the game's foot.</summary>
    readonly Vector2 ankle;
    bool wasAlive = true;
    int eyes;
    float since;
    /// <summary>How far the head is thrown back at the moment, in degrees.</summary>
    float thrown;

    public readonly Body Body;

    IEnumerable<Part> Shown => tail == null ? parts.Values : parts.Values.Append(tail);

    public Wearer(Body body, Paint paint)
    {
        (Body, current) = (body, this);
        Add("Head", 1, Bone.Neck, Bone.Head, Bone.LeftEye, Bone.RightEye, Bone.Jaw);
        Add("UpTorso", 0.4f, Bone.Chest, Bone.UpperChest, Bone.LeftShoulder, Bone.RightShoulder);
        Add("DownTorso", 0.4f, Bone.Hips, Bone.Spine);
        foreach (var side in Sides)
        {
            Add("UpArm" + side.Name, 0.4f, side.UpperArm);
            Add("DownArm" + side.Name, 0.4f, side.LowerArm);
            Add("Hand" + side.Name, 0.4f, Enumerable.Range((int)side.FirstFinger, side.LastFinger - side.FirstFinger + 1).Select(finger => (Bone)finger).Append(side.Hand).ToArray());
            Add("Thigh" + side.Name, 0.4f, side.UpperLeg);
            Add("Crus" + side.Name, 0.4f, side.LowerLeg);
            Add("Foot" + side.Name, 0.4f, side.Foot, side.Toes);
        }
        TailScript behind = body.GetComponentInChildren<TailScript>();
        if (behind != null) tail = new Part(behind.transform, new Cutout.Piece(new Bone[0], 2, tail: true));
        look = body.GetComponentInChildren<FacialExpression>();
        face = look == null ? new SpriteRenderer[0] : new[] { look.eyes, look.nosebleedSprite };

        // The same body upright, with straight legs on whole feet and hanging arms.
        Part foot = parts["FootF"], crus = parts["CrusF"];
        Vector2 toes = new Vector2(0, foot.Bottom) - foot.Anchor;
        float leg = ((crus.Holder - parts["ThighF"].Anchor).magnitude + (foot.Holder - crus.Anchor).magnitude + toes.magnitude) * Shorter;
        float high = leg * Ankle, down = -Turn(toes, Stand).y - high;
        thigh = shin = (leg - high) / 2;
        ankle = foot.Anchor + Turn(new Vector2(down * Lean, -down), -Stand);
        ground = parts["ThighF"].Holder.y - leg;
        Dictionary<string, Pose> rest = AtRest();
        trunk = (rest["UpTorso"][parts["Head"].Holder] - rest["DownTorso"][parts["ThighF"].Holder]).magnitude;
        Move(rest);
        Matrix4x4 toStand = stand.transform.worldToLocalMatrix;
        float metersPerUnit = Height / (trunk + leg);
        character = Character.Me(new Skeleton(stand.transform, joints.Select(joint => (joint.Key, joint.Value, toStand * joint.Value.localToWorldMatrix)).ToList(), metersPerUnit, followJoints: true), paint);
        cutout = new Cutout(character, paint, Shown.Select(part => part.Piece).ToArray());
        foreach (Part part in parts.Values) part.Hurt();
        Sona.Unity.Engine.Stopped += Dispose;
    }

    public static void Attacked(Body body)
    {
        if (current != null && current.Body == body) current.character.Report(Trigger.Attacking);
    }

    public void Update(int pixels, float seconds)
    {
        Matrix4x4 toBody = Body.transform.worldToLocalMatrix;
        foreach (var (name, part) in parts) now[name] = Seen(toBody * part.Place.localToWorldMatrix);
        stand.transform.SetPositionAndRotation(Body.transform.TransformPoint(0, ground, 0), Quaternion.LookRotation(Body.transform.right * Mathf.Sign(Body.transform.localScale.x), Body.transform.up));
        Move(now);
        Report(seconds);
        character.Update(seconds);

        Matrix4x4 up = Matrix4x4.Translate(Vector3.down * ground);
        // The game makes limbs thinner and thicker with the weight of the body, and avatars go along. Only the tail it also turns over.
        foreach (var (name, pose) in now) parts[name].Piece.Place = up * Matrix4x4.TRS(pose.Middle, Quaternion.Euler(0, 0, pose.Angle), Vector3.one);
        if (tail != null) tail.Piece.Place = up * toBody * tail.Place.localToWorldMatrix;
        cutout.Draw(pixels);
        Show(character.Dressed);
    }

    public void Dispose()
    {
        Sona.Unity.Engine.Stopped -= Dispose;
        if (current == this) current = null;
        character.Dispose();
        if (Body != null) Show(false);
        cutout.Dispose();
        Object.Destroy(stand);
    }

    void Add(string name, float room, params Bone[] bones)
    {
        Limb? limb = Array.Find(Body.limbs, limb => limb.name == name);
        if (limb == null) throw new InvalidOperationException($"This body has no {name}");
        parts[name] = new Part(limb.transform, new Cutout.Piece(bones, room));
    }

    void Show(bool dressed)
    {
        foreach (Part part in Shown) part.Show(dressed);
        foreach (SpriteRenderer own in face)
        {
            if (own != null) own.forceRenderingOff = dressed;
        }
    }

    void Report(float seconds)
    {
        float hurt = parts.Values.Sum(part => part.Hurt());
        if (hurt > Scratch) character.Report(Trigger.Damaged, Mathf.Min(hurt / Worst, 1));
        bool alive = Body.alive;
        if (wasAlive && !alive) character.Report(Trigger.Dying);
        wasAlive = alive;
        character.Report(Trigger.Dead, !alive);
        character.Report(Trigger.Sleeping, alive && !Body.conscious);
        character.Report(Trigger.LowHealth, alive && Body.isDying);

        Talker talker = Body.talker;
        bool talks = alive && talker != null && talker.currentString != null && talker.timeSinceTalked * Letters < talker.currentString.Length;
        float voice = talks ? 0.5f + 0.5f * Mathf.Abs(Mathf.Sin(Time.time * Syllables * Mathf.PI)) : 0;
        if (look == null) return;
        // The game opens the mouth of its own character to bark, eat, pant and scream.
        Sprite mouth = look.head.sprite;
        float open = mouth == look.defaultHeadMouth ? 1 : mouth == look.defaultHeadMouthHalf ? 0.5f : 0;
        character.Mouth(Mathf.Max(voice, open));
        // From the side a mouth is small, and a dog throws its head back to bark.
        thrown = Mathf.Lerp(thrown, open * Throw, 1 - Mathf.Exp(-seconds * Haste));

        Sprite now = look.eyes.sprite;
        int seen = look.eyeList.FindIndex(eye => eye.front == now || eye.back == now);
        since = seen == eyes ? since + seconds : 0;
        eyes = seen;
        // Somebody without eyes keeps them shut.
        if (since > Blink || seen > 2) character.Feel(seen < 0 ? Mood.Asleep : seen < Moods.Length ? Moods[seen] : Mood.Calm);
    }

    static Pose Seen(Matrix4x4 limb) => new(limb.GetColumn(3), Mathf.Atan2(limb.m10, limb.m00) * Mathf.Rad2Deg);

    static Vector2 Turn(Vector2 way, float degrees) => Quaternion.Euler(0, 0, degrees) * way;

    Dictionary<string, Pose> AtRest()
    {
        var rest = new Dictionary<string, Pose> { ["DownTorso"] = new(Vector2.zero, 0) };
        void Hang(string name, Vector2 joint, float angle = 0) => rest[name] = new Pose(joint - Turn(parts[name].Anchor, angle), angle);
        Hang("UpTorso", parts["UpTorso"].Holder);
        Hang("Head", rest["UpTorso"][parts["Head"].Holder]);
        foreach (string side in Sides.Select(side => side.Name))
        {
            Hang("UpArm" + side, rest["UpTorso"][parts["UpArm" + side].Holder]);
            Hang("DownArm" + side, rest["UpArm" + side][parts["DownArm" + side].Holder]);
            Hang("Hand" + side, rest["DownArm" + side][parts["Hand" + side].Holder]);
            Hang("Thigh" + side, parts["Thigh" + side].Holder);
            Vector2 low = parts["Thigh" + side].Holder + Vector2.down * (thigh + shin);
            rest["Foot" + side] = new Pose(low - Turn(ankle, Stand), Stand);
        }
        return rest;
    }

    /// <summary>Puts the joints where the limbs are.</summary>
    void Move(Dictionary<string, Pose> limbs)
    {
        Pose hips = limbs["DownTorso"], chest = limbs["UpTorso"], head = limbs["Head"];
        Vector2 low = hips[parts["ThighF"].Holder], waist = chest[parts["UpTorso"].Anchor], neck = head[parts["Head"].Anchor];
        float middle = Mathf.LerpAngle(hips.Angle, chest.Angle, 0.5f);
        Put(Bone.Hips, Vector2.Lerp(low, waist, 0.1f), hips.Angle, 0);
        Put(Bone.Spine, Vector2.Lerp(low, waist, 0.5f), middle, 0);
        Put(Bone.Chest, waist, chest.Angle, 0);
        Put(Bone.Neck, neck, Mathf.LerpAngle(chest.Angle, head.Angle, 0.5f), 0);
        Put(Bone.Head, neck + Turn(Vector2.up * 0.2f, head.Angle), head.Angle + thrown, 0);
        foreach (var side in Sides)
        {
            Hang("UpArm" + side.Name, side.UpperArm);
            Hang("DownArm" + side.Name, side.LowerArm);
            Hang("Hand" + side.Name, side.Hand);
            void Hang(string name, Bone bone) => Put(bone, limbs[name][parts[name].Anchor], limbs[name].Angle, side.Sign * Shoulders * trunk);

            // The feet stay where the game puts them, and the knees bend forward as far as they have to.
            Pose foot = limbs["Foot" + side.Name];
            Vector2 hip = hips[parts["Thigh" + side.Name].Holder], end = foot[ankle], way = end - hip;
            float far = Mathf.Clamp(way.magnitude, 0.01f, thigh + shin), along = (thigh * thigh - shin * shin + far * far) / (2 * far);
            Vector2 ahead = way.normalized, knee = hip + ahead * along + new Vector2(-ahead.y, ahead.x) * Mathf.Sqrt(Mathf.Max(thigh * thigh - along * along, 0));
            float aside = side.Sign * Hips * trunk;
            Put(side.UpperLeg, hip, Down(knee - hip), aside);
            Put(side.LowerLeg, knee, Down(end - knee), aside);
            Put(side.Foot, end, foot.Angle - Stand, aside);
        }

        static float Down(Vector2 way) => Vector2.SignedAngle(Vector2.down, way);
    }

    /// <summary>The avatar stands in space and looks along the game's X axis, so what turns there in the picture nods here.</summary>
    void Put(Bone bone, Vector2 place, float angle, float side)
    {
        if (!joints.TryGetValue(bone, out Transform joint))
        {
            joints[bone] = joint = new GameObject(bone.ToString()).transform;
            joint.SetParent(stand.transform, false);
        }
        joint.localPosition = new Vector3(side, place.y - ground, place.x);
        joint.localRotation = Quaternion.Euler(-angle, 0, 0);
    }
}

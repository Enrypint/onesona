using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

namespace Sona.Unity;

/// <summary>Where the bones of a game's character are, now and at rest.</summary>
public sealed unsafe class Skeleton
{
    static readonly Matrix4x4 Missing = new(Vector4.one * float.NaN, Vector4.one * float.NaN, Vector4.one * float.NaN, Vector4.one * float.NaN);

    /// <summary>How high the lowest joint of somebody is who stands or lies, in metres.</summary>
    const float Ankle = 0.1f;
    /// <summary>A joint that is closer to the origin of its mesh is not in it.</summary>
    const float Nowhere = 0.001f;

    /// <summary>Joints that the engine does not know. They come after its own.</summary>
    const int LeftWrist = Native.Bones, RightWrist = Native.Bones + 1, Joints = Native.Bones + 2;

    readonly Transform root;
    readonly Transform?[] bones = new Transform?[Joints];
    readonly Matrix4x4[] rest = Enumerable.Repeat(Missing, Joints).ToArray();
    readonly Func<Transform, int> find;
    readonly float metersPerUnit;
    readonly bool followJoints;
    readonly bool moves;
    /// <summary>The size of a body that leaves its root behind.</summary>
    readonly Func<Vector3>? looseScale;
    Quaternion heading = Quaternion.identity;

    internal readonly uint Rig;

    /// <summary>Finds bones in the skins of a character by their names, or with <paramref name="humanoid"/> when the names are odd.
    /// <paramref name="rename"/> turns names that the engine cannot guess into ones like "Upper Arm.L". <paramref name="root"/> stands
    /// between the feet and faces forward. With <paramref name="followJoints"/> the avatar's hands reach what the game holds, instead of
    /// keeping the avatar's proportions. A <paramref name="loose"/> body leaves the root behind, which then only tells its size. With
    /// <paramref name="longHands"/> the bones of its hands lie somewhere in the palms, and the joints before them are the wrists. The skins of a
    /// <paramref name="stray"/> body lie turned and moved below the root, so that only its bones tell how it rests.</summary>
    public Skeleton(Transform root, SkinnedMeshRenderer[] skins, float metersPerUnit = 1, bool followJoints = false, Animator? humanoid = null, Func<Transform, string>? rename = null, bool loose = false, bool longHands = false, bool stray = false)
        : this(root, metersPerUnit, followJoints)
    {
        Transform?[]? known = humanoid == null ? null : Known(humanoid);
        if (known != null && longHands)
        {
            known[LeftWrist] = Wrist(known[(int)Bone.LeftHand], known[(int)Bone.LeftLowerArm]);
            known[RightWrist] = Wrist(known[(int)Bone.RightHand], known[(int)Bone.RightLowerArm]);
        }
        find = part => known != null ? Array.FindIndex(known, other => other == part) : Guess(part, rename);
        moves = true;
        Matrix4x4 toRoot = root.worldToLocalMatrix;
        var rests = skins.Select(skin => Rests(skin, stray ? Matrix4x4.identity : toRoot * skin.transform.localToWorldMatrix)).OrderByDescending(joints => stray ? joints.Count : Worth(joints)).Take(stray ? 1 : skins.Length).ToList();
        foreach (bool unused in new[] { false, true })
        {
            foreach (var joint in rests.SelectMany(skin => skin).Where(joint => joint.Unused == unused && bones[joint.Bone] is null))
            {
                (bones[joint.Bone], rest[joint.Bone]) = (joint.Part, joint.Place);
            }
        }
        foreach ((Bone hand, int wrist) in new[] { (Bone.LeftHand, LeftWrist), (Bone.RightHand, RightWrist) })
        {
            if (bones[wrist] is not null) rest[(int)hand].SetColumn(3, rest[wrist].GetColumn(3));
        }
        if (stray && IsHuman) StandUp(Length(bone => toRoot.MultiplyPoint3x4(Find(bone))) / Length(At));
        if (loose && Has(Bone.Hips)) looseScale = () => root.lossyScale;
        Rig = Register();
    }

    /// <summary>For a body that falls and climbs freely, so that no root stands below it. Which way is up tells the pose in which its
    /// <paramref name="skin"/> rests.</summary>
    public Skeleton(SkinnedMeshRenderer skin, Func<Transform, string>? rename = null) : this(skin.transform, 1, followJoints: true)
    {
        find = part => Guess(part, rename);
        (moves, looseScale) = (true, () => Vector3.one);
        Matrix4x4 size = Matrix4x4.Scale(skin.transform.lossyScale);
        Matrix4x4[] binds = skin.sharedMesh.bindposes;
        Transform[] parts = skin.bones;
        for (int i = 0; i < parts.Length; i++)
        {
            if (Take(parts[i]) is { } bone) rest[bone] = size * binds[i].inverse;
        }
        StandUp(1);
        Rig = Register();
    }

    /// <summary>For a body that has no human bones: the avatar moves by itself, see <see cref="Character.Move"/>.</summary>
    public Skeleton(Transform root, float height, float metersPerUnit = 1) : this(root, metersPerUnit, false)
    {
        rest[(int)Bone.Hips] = Matrix4x4.Translate(Vector3.up * height * 0.53f);
        rest[(int)Bone.Head] = Matrix4x4.Translate(Vector3.up * height * 0.87f);
        Rig = Register();
    }

    /// <summary>For a body of stiff parts, which has no skin to tell how it rests. The <paramref name="joints"/> come with their places
    /// relative to the root while the body stands upright. Arms without elbows hang down then.</summary>
    public Skeleton(Transform root, IEnumerable<(Bone Bone, Transform Joint, Matrix4x4 Place)> joints, float metersPerUnit = 1, bool followJoints = false)
        : this(root, metersPerUnit, followJoints)
    {
        moves = true;
        foreach ((Bone bone, Transform joint, Matrix4x4 place) in joints) (bones[(int)bone], rest[(int)bone]) = (joint, place);
        Rig = Register();
    }

    /// <summary>For another body with the bones of <paramref name="like"/>: the arms in first person, or, when it is
    /// <paramref name="loose"/>, somebody who fell dead. It rests like the first body, since its own root can be anywhere.</summary>
    public Skeleton(Skeleton like, Transform root, SkinnedMeshRenderer skin, bool followJoints = false, bool loose = false)
        : this(root, like.metersPerUnit, followJoints)
    {
        (find, rest, moves) = (like.find, like.rest, true);
        Vector3 size = like.root.lossyScale;
        if (loose) looseScale = () => size;
        foreach (Transform part in skin.bones) Take(part);
        Rig = Register();
    }

    Skeleton(Transform root, float metersPerUnit, bool followJoints)
    {
        (this.root, this.metersPerUnit, this.followJoints) = (root, metersPerUnit, followJoints);
        find = _ => -1;
    }

    internal bool Gone => root == null;

    /// <summary>Megabonk lacks the function that Unity has for this.</summary>
    internal static bool IsMirrored(Matrix4x4 place) => Vector3.Dot(Vector3.Cross(place.GetColumn(0), place.GetColumn(1)), place.GetColumn(2)) < 0;

    /// <summary>Where the avatar stands. It has the size of the game's character only if its joints follow that character.</summary>
    internal Matrix4x4 Place
    {
        get
        {
            Matrix4x4 frame = Frame;
            // Some lobbies show a character the wrong way round, with everything it holds.
            return followJoints ? frame : Matrix4x4.TRS(frame.GetColumn(3), Quaternion.LookRotation(frame.GetColumn(2), frame.GetColumn(1)), new Vector3(IsMirrored(frame) ? -1 : 1, 1, 1));
        }
    }

    Matrix4x4 Frame => looseScale is { } scale ? Matrix4x4.TRS(Floor(), Heading(), scale()) : root.localToWorldMatrix;

    /// <summary>Whether it has all that an avatar needs to move like it. Without that, take a skeleton that moves by itself.</summary>
    public bool IsHuman => new[]
    {
        Bone.Hips, Bone.LeftUpperArm, Bone.LeftLowerArm, Bone.RightUpperArm, Bone.RightLowerArm,
        Bone.LeftUpperLeg, Bone.LeftLowerLeg, Bone.LeftFoot, Bone.RightUpperLeg, Bone.RightLowerLeg, Bone.RightFoot,
    }.All(Has);

    internal bool Has(Bone bone) => bones[(int)bone] is not null;

    /// <summary>The human bone on which something hangs.</summary>
    internal Bone? Above(Transform thing)
    {
        for (Transform part = thing.parent; part != null && part != root; part = part.parent)
        {
            int bone = Array.FindIndex(bones, 0, Native.Bones, other => other == part);
            if (bone >= 0) return (Bone)bone;
        }
        return null;
    }

    /// <summary>The hand that holds something. While both are at it, the one from <paramref name="before"/> keeps it.</summary>
    internal Bone Holder(Transform thing, Bone before)
    {
        Bone other = before == Bone.LeftHand ? Bone.RightHand : Bone.LeftHand;
        if (!Has(before) || !Has(other)) return Has(other) ? other : before;
        return (Find(other) - thing.position).magnitude * 2 < (Find(before) - thing.position).magnitude ? other : before;
    }

    internal Vector3 Find(Bone bone) => bones[(int)bone]!.position;

    /// <summary>Writes one matrix per human bone, relative to the root. Returns false for a body without human bones.</summary>
    internal bool Read(Matrix4x4* pose)
    {
        if (!moves) return false;
        Matrix4x4 toRoot = Frame.inverse;
        for (int i = 0; i < Native.Bones; i++)
        {
            pose[i] = bones[i] is { } bone ? toRoot * bone.localToWorldMatrix : Missing;
        }
        if (bones[LeftWrist] is { } left) pose[(int)Bone.LeftHand].SetColumn(3, (toRoot * left.localToWorldMatrix).GetColumn(3));
        if (bones[RightWrist] is { } right) pose[(int)Bone.RightHand].SetColumn(3, (toRoot * right.localToWorldMatrix).GetColumn(3));
        return true;
    }

    /// <summary>The first joint after the lower arm on the way to the hand.</summary>
    static Transform? Wrist(Transform? hand, Transform? arm)
    {
        if (hand == null || arm == null || hand.parent == arm) return null;
        Transform wrist = hand.parent;
        while (wrist != null && wrist.parent != arm) wrist = wrist.parent;
        return wrist;
    }

    Vector3 At(Bone bone) => rest[(int)bone].GetColumn(3);

    /// <summary>Of a thigh.</summary>
    static float Length(Func<Bone, Vector3> place) => (place(Bone.LeftUpperLeg) - place(Bone.LeftLowerLeg)).magnitude;

    /// <summary>Puts the rest pose on its feet, makes it look forward and changes its size.</summary>
    void StandUp(float size)
    {
        Vector3 feet = (At(Bone.LeftFoot) + At(Bone.RightFoot)) / 2, shoulders = (At(Bone.LeftUpperArm) + At(Bone.RightUpperArm)) / 2;
        Vector3 up = ((Has(Bone.Head) ? At(Bone.Head) : shoulders) - feet).normalized, forward = Vector3.Cross(At(Bone.RightUpperArm) - At(Bone.LeftUpperArm), up);
        Matrix4x4 upright = Matrix4x4.Translate(Vector3.up * Ankle) * Matrix4x4.Scale(Vector3.one * size) * Matrix4x4.TRS(feet, Quaternion.LookRotation(forward, up), Vector3.one).inverse;
        for (int i = 0; i < Native.Bones; i++) rest[i] = upright * rest[i];
    }

    static Transform?[] Known(Animator humanoid)
    {
        var known = new Transform?[Joints];
        for (var bone = HumanBodyBones.Hips; bone < HumanBodyBones.LastBone; bone++)
        {
            // Unity calls the first two joints of a thumb proximal and intermediate, the engine metacarpal and proximal.
            string name = bone.ToString().Replace("ThumbProximal", "Thumb1").Replace("ThumbIntermediate", "Thumb2");
            int index = Native.sona_guess_bone(name);
            if (index >= 0) known[index] = humanoid.GetBoneTransform(bone);
        }
        return known;
    }

    /// <summary>How the bones of a <paramref name="skin"/> at this <paramref name="place"/> rest. A hood or a head often has all the bones of the body, but
    /// those that do not move it rest in its origin, as if they were nowhere.</summary>
    List<(int Bone, Transform Part, Matrix4x4 Place, bool Unused)> Rests(SkinnedMeshRenderer skin, Matrix4x4 place)
    {
        var joints = new List<(int, Transform, Matrix4x4, bool)>();
        Transform[] parts = skin.bones;
        Matrix4x4[] binds = skin.sharedMesh.bindposes;
        for (int i = 0; i < parts.Length && i < binds.Length; i++)
        {
            int bone = parts[i] == null ? -1 : find(parts[i]);
            Matrix4x4 rest = binds[i].inverse;
            if (bone >= 0) joints.Add((bone, parts[i], place * rest, ((Vector3)rest.GetColumn(3)).magnitude < Nowhere));
        }
        return joints;
    }

    /// <summary>The skin that knows most bones is the body itself, and right where a belt or a glove is not. One that lies on its back until the
    /// bones lift it knows nothing.</summary>
    static int Worth(List<(int Bone, Transform Part, Matrix4x4 Place, bool Unused)> skin)
    {
        var used = skin.Where(joint => !joint.Unused).ToList();
        float? Height(Bone bone) => used.Where(joint => joint.Bone == (int)bone).Select(joint => (float?)joint.Place.m13).FirstOrDefault();
        return Height(Bone.Head) <= Height(Bone.Hips) ? 0 : used.Count;
    }

    /// <summary>Remembers a bone of the game. Returns null when it is none of a human's, or not the first of its kind.</summary>
    int? Take(Transform part)
    {
        if (part == null) return null;
        int bone = find(part);
        if (bone < 0 || bones[bone] is not null) return null;
        bones[bone] = part;
        return bone;
    }

    /// <summary>Below the hips, at the height of whatever is lowest.</summary>
    Vector3 Floor()
    {
        Vector3 hips = Find(Bone.Hips);
        float lowest = hips.y;
        foreach (Transform? bone in bones)
        {
            if (bone is not null) lowest = Mathf.Min(lowest, bone.position.y);
        }
        return new Vector3(hips.x, lowest - Ankle, hips.z);
    }

    /// <summary>Where the front of the hips points, or did before they lay down.</summary>
    Quaternion Heading()
    {
        Vector3 front = bones[(int)Bone.Hips]!.rotation * Quaternion.Inverse(rest[(int)Bone.Hips].rotation) * Vector3.forward;
        front.y = 0;
        return front.magnitude > 0.5f ? heading = Quaternion.LookRotation(front) : heading;
    }

    /// <summary>Turns the names of body parts that some games use, such as Elbow_L, into names of bones.</summary>
    public static string NameOfPart(string part)
    {
        string[] words = part.Split('_');
        string name = words[0] switch
        {
            "Hip" when words.Length == 1 => "hips",
            "Mid" => "spine",
            "Torso" => "chest",
            "Arm" => "upper arm",
            "Elbow" => "lower arm",
            "Leg" => "upper leg",
            "Knee" => "lower leg",
            _ => words[0],
        };
        return words.Length == 1 ? name : $"{name}.{words[1]}";
    }

    static int Guess(Transform part, Func<Transform, string>? rename) => Native.sona_guess_bone(rename == null ? part.name : rename(part));

    uint Register()
    {
        // Unity's X axis points to a character's right, the engine's to its left.
        float* axes = stackalloc float[9] { -1, 0, 0, 0, 1, 0, 0, 0, 1 };
        fixed (Matrix4x4* matrices = rest) return Native.sona_rig(axes, metersPerUnit, followJoints, matrices);
    }
}

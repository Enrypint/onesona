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

    readonly Transform root;
    readonly Transform?[] bones = new Transform?[Native.Bones];
    readonly Matrix4x4[] rest = Enumerable.Repeat(Missing, Native.Bones).ToArray();
    readonly Func<Transform, int> find;
    readonly float metersPerUnit;
    readonly bool followJoints;
    readonly bool moves;
    /// <summary>For a body that falls away from its root.</summary>
    readonly Vector3? looseScale;
    Quaternion heading = Quaternion.identity;

    internal readonly uint Rig;

    /// <summary>Finds bones in the skins of a character by their names, or with <paramref name="humanoid"/> when the names are odd.
    /// <paramref name="rename"/> turns names that the engine cannot guess into ones like "Upper Arm.L". <paramref name="root"/> stands
    /// between the feet and faces forward. With <paramref name="followJoints"/> the avatar's hands reach what the game holds, instead of
    /// keeping the avatar's proportions.</summary>
    public Skeleton(Transform root, SkinnedMeshRenderer[] skins, float metersPerUnit = 1, bool followJoints = false, Animator? humanoid = null, Func<Transform, string>? rename = null)
        : this(root, metersPerUnit, followJoints)
    {
        Transform?[]? known = humanoid == null ? null : Known(humanoid);
        find = part => known != null ? Array.FindIndex(known, other => other == part) : Guess(part, rename);
        moves = true;
        foreach (SkinnedMeshRenderer skin in skins)
        {
            Transform[] parts = skin.bones;
            Matrix4x4[] binds = skin.sharedMesh.bindposes;
            Matrix4x4 place = root.worldToLocalMatrix * skin.transform.localToWorldMatrix;
            for (int i = 0; i < parts.Length; i++)
            {
                if (Take(parts[i]) is { } bone) rest[bone] = place * binds[i].inverse;
            }
        }
        Rig = Register();
    }

    /// <summary>For a body that falls and climbs freely, so that no root stands below it. Which way is up tells the pose in which its
    /// <paramref name="skin"/> rests.</summary>
    public Skeleton(SkinnedMeshRenderer skin, Func<Transform, string>? rename = null) : this(skin.transform, 1, followJoints: true)
    {
        find = part => Guess(part, rename);
        (moves, looseScale) = (true, Vector3.one);
        Matrix4x4 size = Matrix4x4.Scale(skin.transform.lossyScale);
        Matrix4x4[] binds = skin.sharedMesh.bindposes;
        Transform[] parts = skin.bones;
        for (int i = 0; i < parts.Length; i++)
        {
            if (Take(parts[i]) is { } bone) rest[bone] = size * binds[i].inverse;
        }

        Vector3 At(Bone bone) => rest[(int)bone].GetColumn(3);
        Vector3 feet = (At(Bone.LeftFoot) + At(Bone.RightFoot)) / 2, up = (At(Bone.Head) - feet).normalized;
        Vector3 forward = Vector3.Cross(At(Bone.RightUpperArm) - At(Bone.LeftUpperArm), up);
        Matrix4x4 upright = Matrix4x4.TRS(feet - up * Ankle, Quaternion.LookRotation(forward, up), Vector3.one).inverse;
        for (int i = 0; i < Native.Bones; i++) rest[i] = upright * rest[i];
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
    public Skeleton(Transform root, IEnumerable<(Bone Bone, Transform Joint, Matrix4x4 Place)> joints) : this(root, 1, false)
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
        if (loose) looseScale = like.root.lossyScale;
        foreach (Transform part in skin.bones) Take(part);
        Rig = Register();
    }

    Skeleton(Transform root, float metersPerUnit, bool followJoints)
    {
        (this.root, this.metersPerUnit, this.followJoints) = (root, metersPerUnit, followJoints);
        find = _ => -1;
    }

    internal bool Gone => root == null;

    /// <summary>Where the avatar stands. It has the size of the game's character only if its joints follow that character.</summary>
    internal Matrix4x4 Place
    {
        get
        {
            Matrix4x4 frame = Frame;
            return followJoints ? frame : Matrix4x4.TRS(frame.GetColumn(3), frame.rotation, Vector3.one);
        }
    }

    Matrix4x4 Frame => looseScale is { } scale ? Matrix4x4.TRS(Floor(), Heading(), scale) : root.localToWorldMatrix;

    internal bool Has(Bone bone) => bones[(int)bone] is not null;

    internal Vector3 Find(Bone bone) => bones[(int)bone]!.position;

    /// <summary>Writes one matrix per human bone, relative to the root. Returns false for a body without human bones.</summary>
    internal bool Read(Matrix4x4* pose)
    {
        if (!moves) return false;
        Matrix4x4 toRoot = Frame.inverse;
        for (int i = 0; i < bones.Length; i++)
        {
            pose[i] = bones[i] is { } bone ? toRoot * bone.localToWorldMatrix : Missing;
        }
        return true;
    }

    static Transform?[] Known(Animator humanoid)
    {
        var known = new Transform?[Native.Bones];
        for (var bone = HumanBodyBones.Hips; bone < HumanBodyBones.LastBone; bone++)
        {
            // Unity calls the first two joints of a thumb proximal and intermediate, the engine metacarpal and proximal.
            string name = bone.ToString().Replace("ThumbProximal", "Thumb1").Replace("ThumbIntermediate", "Thumb2");
            int index = Native.sona_guess_bone(name);
            if (index >= 0) known[index] = humanoid.GetBoneTransform(bone);
        }
        return known;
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

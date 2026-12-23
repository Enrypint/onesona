using System;
using UnityEngine;

namespace Sona.Unity;

/// <summary>Where the bones of a game's character are, now and at rest.</summary>
public sealed unsafe class Skeleton
{
    static readonly Matrix4x4 Missing = new(Vector4.one * float.NaN, Vector4.one * float.NaN, Vector4.one * float.NaN, Vector4.one * float.NaN);

    readonly Transform root;
    readonly Transform?[] bones = new Transform?[Native.Bones];
    readonly bool followJoints;
    readonly bool moves;

    internal readonly uint Rig;

    /// <summary>Finds bones in the skins of a character by their names, or with <paramref name="humanoid"/> when the names are odd.
    /// <paramref name="root"/> stands between the feet and faces forward. With <paramref name="followJoints"/> the avatar's hands reach
    /// what the game holds, instead of keeping the avatar's proportions.</summary>
    public Skeleton(Transform root, SkinnedMeshRenderer[] skins, float metersPerUnit = 1, bool followJoints = false, Animator? humanoid = null)
    {
        this.root = root;
        this.followJoints = followJoints;
        moves = true;
        Transform?[]? known = humanoid == null ? null : Known(humanoid);
        Matrix4x4* rest = stackalloc Matrix4x4[Native.Bones];
        for (int i = 0; i < Native.Bones; i++) rest[i] = Missing;
        foreach (SkinnedMeshRenderer skin in skins)
        {
            Transform[] parts = skin.bones;
            Matrix4x4[] binds = skin.sharedMesh.bindposes;
            Matrix4x4 place = root.worldToLocalMatrix * skin.transform.localToWorldMatrix;
            for (int i = 0; i < parts.Length; i++)
            {
                Transform part = parts[i];
                if (part == null) continue;
                int bone = known == null ? Native.sona_guess_bone(part.name) : Array.FindIndex(known, other => other == part);
                if (bone < 0 || bones[bone] is not null) continue;
                bones[bone] = part;
                rest[bone] = place * binds[i].inverse;
            }
        }
        Rig = Register(rest, metersPerUnit);
    }

    /// <summary>For a body that has no human bones: the avatar moves by itself, see <see cref="Character.Move"/>.</summary>
    public Skeleton(Transform root, float height, float metersPerUnit = 1)
    {
        this.root = root;
        Matrix4x4* rest = stackalloc Matrix4x4[Native.Bones];
        for (int i = 0; i < Native.Bones; i++) rest[i] = Missing;
        rest[(int)Bone.Hips] = Matrix4x4.Translate(Vector3.up * height * 0.53f);
        rest[(int)Bone.Head] = Matrix4x4.Translate(Vector3.up * height * 0.87f);
        Rig = Register(rest, metersPerUnit);
    }

    internal bool Gone => root == null;

    /// <summary>Where the avatar stands. It has the size of the game's character only if its joints follow that character.</summary>
    internal Matrix4x4 Place => followJoints ? root.localToWorldMatrix : Matrix4x4.TRS(root.position, root.rotation, Vector3.one);

    internal bool Has(Bone bone) => bones[(int)bone] is not null;

    internal Vector3 Find(Bone bone) => bones[(int)bone]!.position;

    /// <summary>Writes one matrix per human bone, relative to the root. Returns false for a body without human bones.</summary>
    internal bool Read(Matrix4x4* pose)
    {
        if (!moves) return false;
        Matrix4x4 toRoot = root.worldToLocalMatrix;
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

    uint Register(Matrix4x4* rest, float metersPerUnit)
    {
        // Unity's X axis points to a character's right, the engine's to its left.
        float* axes = stackalloc float[9] { -1, 0, 0, 0, 1, 0, 0, 0, 1 };
        return Native.sona_rig(axes, metersPerUnit, followJoints, rest);
    }
}

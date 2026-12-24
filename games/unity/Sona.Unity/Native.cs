using System;
using System.Runtime.InteropServices;

namespace Sona.Unity;

/// <summary>The engine's C interface, described in <c>crates/sona-native/src/lib.rs</c>. Only the main thread calls it.</summary>
static unsafe class Native
{
    public const uint Version = 1;
    public const int Bones = 55;
    const string Library = "sona_native";

    [StructLayout(LayoutKind.Sequential)]
    public struct Frame
    {
        public ulong Model;
        public IntPtr Vertices;
        public Draw* Draws;
        public int VertexCount;
        public int DrawCount;
        public uint Look;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct Draw
    {
        public int FirstIndex;
        public int IndexCount;
        public int Material;
        public View Views;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct Model
    {
        public int* Indices;
        public Material* Materials;
        public Image* Images;
        public int IndexCount;
        public int MaterialCount;
        public int ImageCount;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct Material
    {
        public UnityEngine.Color Color;
        public float EmissiveRed, EmissiveGreen, EmissiveBlue;
        public float AlphaCutoff;
        public int Texture;
        public int EmissiveTexture;
        public int NormalTexture;
        public Alpha Alpha;
        public int DoubleSided;
        public int Shading;
    }

    public enum Alpha { Opaque, Cutout, Blended }

    [StructLayout(LayoutKind.Sequential)]
    public struct Image
    {
        public IntPtr Pixels;
        public int Width;
        public int Height;
    }

    /// <summary>Loads the library from its full path. Later calls find it by its name.</summary>
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr LoadLibraryW(string path);

    [DllImport(Library)]
    public static extern uint sona_version();

    [DllImport(Library)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool sona_start([MarshalAs(UnmanagedType.LPUTF8Str)] string game, IntPtr home);

    [DllImport(Library)]
    public static extern void sona_stop();

    [DllImport(Library)]
    public static extern uint sona_tick();

    [DllImport(Library)]
    public static extern IntPtr sona_state();

    [DllImport(Library)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool sona_set([MarshalAs(UnmanagedType.LPUTF8Str)] string patch);

    [DllImport(Library)]
    public static extern void sona_toggle([MarshalAs(UnmanagedType.LPUTF8Str)] string name, [MarshalAs(UnmanagedType.I1)] bool on);

    [DllImport(Library)]
    public static extern void sona_try_on(uint character, ulong on);

    [DllImport(Library)]
    public static extern Image* sona_wheel(uint size, uint count, int chosen, ulong on);

    [DllImport(Library)]
    public static extern int sona_wheel_at(uint count, float x, float y);

    [DllImport(Library)]
    public static extern uint sona_rig(float* axes, float metersPerUnit, [MarshalAs(UnmanagedType.I1)] bool followJoints, UnityEngine.Matrix4x4* rest);

    [DllImport(Library)]
    public static extern uint sona_add(uint rig, uint kind, [MarshalAs(UnmanagedType.LPUTF8Str)] string? name);

    [DllImport(Library)]
    public static extern void sona_remove(uint character);

    [DllImport(Library)]
    public static extern Frame* sona_pose(uint character, UnityEngine.Matrix4x4* pose, UnityEngine.Matrix4x4* root, float seconds);

    [DllImport(Library)]
    public static extern void sona_stance(uint character, float speed, [MarshalAs(UnmanagedType.I1)] bool airborne);

    [DllImport(Library)]
    public static extern Model* sona_model(uint character);

    [DllImport(Library)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool sona_bone(uint character, Bone bone, UnityEngine.Matrix4x4* matrix);

    [DllImport(Library)]
    public static extern int sona_guess_bone([MarshalAs(UnmanagedType.LPUTF8Str)] string name);

    [DllImport(Library)]
    public static extern void sona_trigger(uint character, Trigger trigger, float value);

    [DllImport(Library)]
    public static extern void sona_speak(uint character, float loudness);

    [DllImport(Library)]
    public static extern void sona_listen(UnityEngine.Matrix4x4* camera);

    [DllImport(Library)]
    public static extern void sona_join([MarshalAs(UnmanagedType.LPUTF8Str)] string player);

    [DllImport(Library)]
    public static extern void sona_leave();
}

/// <summary>What happened to a character, in the order of <c>Trigger</c> in <c>crates/sona/src/manifest.rs</c>.
/// From <see cref="Dead"/> on these are states: 1 while they last, then 0.</summary>
public enum Trigger { Damaged, Dying, Attacking, Killing, Dead, LowHealth, Burning, Sleeping }

/// <summary>The part of an avatar a camera should see.</summary>
[Flags]
public enum View
{
    Full = 1, Headless = 2, Arms = 4, LeftArm = 8, RightArm = 16,
    /// <summary>What <see cref="Headless"/> leaves out. The engine does not know this one, <see cref="AvatarMesh"/> does.</summary>
    Head = 32,
}

/// <summary>The bones of an avatar, in the order of <c>crates/sona/src/human.rs</c>.</summary>
public enum Bone
{
    Hips, Spine, Chest, UpperChest, Neck, Head, LeftEye, RightEye, Jaw, LeftUpperLeg, LeftLowerLeg, LeftFoot, LeftToes,
    RightUpperLeg, RightLowerLeg, RightFoot, RightToes, LeftShoulder, LeftUpperArm, LeftLowerArm, LeftHand, RightShoulder,
    RightUpperArm, RightLowerArm, RightHand, LeftThumbMetacarpal, LeftThumbProximal, LeftThumbDistal, LeftIndexProximal,
    LeftIndexIntermediate, LeftIndexDistal, LeftMiddleProximal, LeftMiddleIntermediate, LeftMiddleDistal, LeftRingProximal,
    LeftRingIntermediate, LeftRingDistal, LeftLittleProximal, LeftLittleIntermediate, LeftLittleDistal, RightThumbMetacarpal,
    RightThumbProximal, RightThumbDistal, RightIndexProximal, RightIndexIntermediate, RightIndexDistal, RightMiddleProximal,
    RightMiddleIntermediate, RightMiddleDistal, RightRingProximal, RightRingIntermediate, RightRingDistal, RightLittleProximal,
    RightLittleIntermediate, RightLittleDistal,
}

// Helpers for building the Unity mods:
//   interop <unity version> <folder>       makes the Unity assemblies that IL2CPP mods compile against
//   check <mod.dll> <assembly folder>...   lists what a mod uses but the installed game lacks

return args switch
{
    ["interop", var version, var folder] => Interop.Make(version, folder),
    ["check", var mod, .. var folders] when folders.Length > 0 => Check.Run(mod, folders),
    _ => Usage(),
};

static int Usage()
{
    Console.Error.WriteLine("usage: interop <unity version> <folder> | check <mod.dll> <assembly folder>...");
    return 2;
}

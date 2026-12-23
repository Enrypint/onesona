using Mono.Cecil;

/// <summary>Finds what a mod uses but a game lacks. Run it on the folder that the mod loader has filled, after every update of the game.</summary>
static class Check
{
    public static int Run(string mod, string[] folders)
    {
        var resolver = new DefaultAssemblyResolver();
        foreach (string folder in folders.Append(Path.GetDirectoryName(Path.GetFullPath(mod))!)) resolver.AddSearchDirectory(folder);
        var module = ModuleDefinition.ReadModule(mod, new ReaderParameters { AssemblyResolver = resolver });

        var missing = module.GetTypeReferences().Where(InGame).Where(type => Try(type.Resolve) == null).Select(type => type.FullName)
            .Concat(module.GetMemberReferences().Where(member => InGame(member.DeclaringType)).Select(Problem).OfType<string>())
            .Concat(module.GetTypes().SelectMany(Patches).Where(patch => !HasMethod(patch.Type, patch.Method)).Select(patch => $"{patch.Type}::{patch.Method} (patched)"))
            .Distinct().Order().ToList();
        missing.ForEach(Console.WriteLine);
        Console.WriteLine(missing.Count == 0 ? "The game has everything the mod uses." : $"{missing.Count} missing");
        return missing.Count == 0 ? 0 : 1;

        bool InGame(TypeReference? type) =>
            type?.GetElementType().Scope is AssemblyNameReference home && folders.Any(folder => File.Exists(Path.Combine(folder, home.Name + ".dll")));
    }

    /// <summary>A game leaves out the parts of Unity that it does not use. The mod loader puts them back, but some of them can only throw.</summary>
    static string? Problem(MemberReference member) => Try(member.Resolve) switch
    {
        null => member.FullName,
        MethodDefinition { HasBody: true } method when method.Body.Instructions[0].Operand is "Method unstripping failed" => $"{member.FullName} (only throws)",
        _ => null,
    };

    /// <summary>Harmony names the methods it patches in attributes, where the compiler does not check them.</summary>
    static IEnumerable<(TypeReference Type, string Method)> Patches(TypeDefinition type) =>
        type.CustomAttributes.Concat(type.Methods.SelectMany(method => method.CustomAttributes))
            .Where(attribute => attribute.AttributeType.Name == "HarmonyPatch" && attribute.ConstructorArguments is [{ Value: TypeReference }, { Value: string }, ..])
            .Select(attribute => ((TypeReference)attribute.ConstructorArguments[0].Value, (string)attribute.ConstructorArguments[1].Value));

    static bool HasMethod(TypeReference type, string method) => Try(type.Resolve)?.Methods.Any(known => known.Name == method) == true;

    static T? Try<T>(Func<T> resolve) where T : class
    {
        try
        {
            return resolve();
        }
        catch (AssemblyResolutionException)
        {
            return null;
        }
    }
}

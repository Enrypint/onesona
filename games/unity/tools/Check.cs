using Mono.Cecil;
using Mono.Cecil.Cil;

/// <summary>Finds what a mod uses but a game lacks. Run it on the folder that the mod loader has filled, after every update of the game.</summary>
static class Check
{
    public static int Run(string mod, string[] folders)
    {
        var resolver = new DefaultAssemblyResolver();
        foreach (string folder in folders.Append(Path.GetDirectoryName(Path.GetFullPath(mod))!)) resolver.AddSearchDirectory(folder);
        var module = ModuleDefinition.ReadModule(mod, new ReaderParameters { AssemblyResolver = resolver });

        var missing = module.GetTypeReferences().Where(InGame).Where(type => Try(type.Resolve) == null).Select(type => type.FullName)
            .Concat(module.GetMemberReferences().Where(member => InGame(member.DeclaringType)).Select(member => Problem(member, InGame)).OfType<string>())
            .Concat(module.GetTypes().SelectMany(Patches).Where(patch => !HasMethod(patch.Type, patch.Method)).Select(patch => $"{patch.Type}::{patch.Method} (patched)"))
            .Distinct().Order().ToList();
        missing.ForEach(Console.WriteLine);
        Console.WriteLine(missing.Count == 0 ? "The game has everything the mod uses." : $"{missing.Count} missing");
        return missing.Count == 0 ? 0 : 1;

        bool InGame(TypeReference? type) =>
            type?.GetElementType().Scope is AssemblyNameReference home && folders.Any(folder => File.Exists(Path.Combine(folder, home.Name + ".dll")));
    }

    static string? Problem(MemberReference member, Func<TypeReference?, bool> here)
    {
        if (Try(member.Resolve) is not { } known) return member.FullName;
        if (Named(member).FirstOrDefault(type => Try(type.Resolve)?.IsValueType == !type.IsValueType) is { } type)
        {
            return $"{member.FullName} ({type.Name} is a {(type.IsValueType ? "class" : "struct")} in the game)";
        }
        return Fails(known as MethodDefinition, [], here) ? $"{member.FullName} (does not work)" : null;
    }

    /// <summary>The types in a signature. It says of each whether it is a class or a struct, and .NET refuses the wrong one.</summary>
    static IEnumerable<TypeReference> Named(MemberReference member)
    {
        IEnumerable<TypeReference> types = member is MethodReference method ? method.Parameters.Select(parameter => parameter.ParameterType).Append(method.ReturnType)
            : member is FieldReference field ? [field.FieldType] : [];
        return types.SelectMany(Parts).Where(type => type.MetadataType is MetadataType.Class or MetadataType.ValueType);

        static IEnumerable<TypeReference> Parts(TypeReference type) => type switch
        {
            GenericInstanceType generic => generic.GenericArguments.SelectMany(Parts).Append(generic.ElementType),
            TypeSpecification wrapped => Parts(wrapped.ElementType),
            _ => [type],
        };
    }

    /// <summary>A game leaves out the parts of Unity that it does not use. The mod loader puts them back, but some of them can only throw, some
    /// call what is still missing, and some give a type to Il2CppInterop that .NET does not let it have.</summary>
    static bool Fails(MethodDefinition? method, HashSet<string> seen, Func<TypeReference?, bool> here)
    {
        if (method is not { HasBody: true } || !seen.Add(method.FullName)) return false;
        if (method.Module.AssemblyReferences.All(home => home.Name != "Il2CppInterop.Runtime")) return false;
        var used = method.Body.Instructions.Select(step => step.Operand).ToList();
        if (used.OfType<MethodReference>().Any(call => call.Name == "il2cpp_runtime_invoke")) return false;
        // This takes a struct for an object, which .NET refuses when the mod calls it.
        if (method.DeclaringType.IsValueType && method.Body.Instructions.Any(step => step.OpCode == OpCodes.Ldarg_0 && step.Next?.Operand is MethodReference { Name: "Il2CppObjectBaseToPtr" or "Il2CppObjectBaseToPtrNotNull" })) return true;
        return used.Any(part => part is "Method unstripping failed"
            or GenericInstanceMethod { Name: "Cast" or "TryCast", GenericArguments: [GenericParameter { HasConstraints: false }] }
            || part is MethodReference call && (Try(call.Resolve) is { } next ? Fails(next, seen, here) : here(call.DeclaringType)));
    }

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

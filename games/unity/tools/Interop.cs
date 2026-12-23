using System.Reflection;
using Il2CppInterop.Generator;
using Il2CppInterop.Generator.Runners;
using Mono.Cecil;
using Mono.Cecil.Cil;
using MethodBody = Mono.Cecil.Cil.MethodBody;

/// <summary>
/// Mod loaders turn a game's Unity assemblies into .NET ones on its first start. This makes the same ones from NuGet packages, so that
/// mods build without the game. The generator expects what a game contains, so the packages are brought into that form first.
/// </summary>
static class Interop
{
    static readonly string[] Modules =
        ["AnimationModule", "CoreModule", "IMGUIModule", "InputLegacyModule", "PhysicsModule", "SharedInternalsModule", "TextRenderingModule", "UIModule"];
    static readonly string[] Libraries = ["mscorlib", "System", "System.Configuration", "System.Core", "System.Numerics", "System.Xml"];

    public static int Make(string version, string folder)
    {
        // Projects that build at the same time all come here. The first one does the work.
        using var turn = new Mutex(false, $"sona-interop-{version}");
        turn.WaitOne();
        if (File.Exists(Path.Combine(folder, "UnityEngine.CoreModule.dll"))) return 0;

        string packages = typeof(Interop).Assembly.GetCustomAttributes<AssemblyMetadataAttribute>().Single(data => data.Key == "Packages").Value!;
        string unity = Path.Combine(packages, "unityengine.modules", version, "lib", "netstandard2.0");
        string framework = Path.Combine(packages, "microsoft.netframework.referenceassemblies.net472", "1.0.3", "build", ".NETFramework", "v4.7.2");
        string[] sources =
        [
            .. Modules.Select(module => Path.Combine(unity, $"UnityEngine.{module}.dll")),
            .. Libraries.Select(library => Path.Combine(framework, library + ".dll")),
        ];

        string input = Directory.CreateTempSubdirectory("sona-interop").FullName;
        Imitate(sources, framework, input);
        var options = new GeneratorOptions
        {
            Source = Directory.GetFiles(input).Select(file => AsmResolver.DotNet.AssemblyDefinition.FromFile(file, createRuntimeContext: false)).ToList(),
            OutputDir = Directory.CreateDirectory(folder).FullName,
            NoXrefCache = true,
        };
        Il2CppInteropGenerator.Create(options).AddInteropAssemblyGenerator().Run();
        Directory.Delete(input, true);
        return 0;
    }

    static void Imitate(string[] sources, string framework, string output)
    {
        var resolver = new DefaultAssemblyResolver();
        foreach (string folder in sources.Select(source => Path.GetDirectoryName(source)!).Distinct()) resolver.AddSearchDirectory(folder);
        var homes = ModuleDefinition.ReadModule(Path.Combine(framework, "Facades", "netstandard.dll")).ExportedTypes
            .Where(type => type.DeclaringType == null)
            .ToDictionary(type => type.FullName, type => (AssemblyNameReference)type.Scope);
        var known = sources.Select(Path.GetFileNameWithoutExtension).ToHashSet();

        foreach (string source in sources)
        {
            var module = ModuleDefinition.ReadModule(source, new ReaderParameters { AssemblyResolver = resolver });
            MoveOutOfNetstandard(module, homes);
            foreach (TypeDefinition type in module.GetTypes()) Simplify(type, known!);
            module.Assembly.Name.PublicKey = [];
            foreach (AssemblyNameReference reference in module.AssemblyReferences) reference.PublicKeyToken = [];
            module.Write(Path.Combine(output, Path.GetFileName(source)));
        }
    }

    static void MoveOutOfNetstandard(ModuleDefinition module, Dictionary<string, AssemblyNameReference> homes)
    {
        AssemblyNameReference? netstandard = module.AssemblyReferences.FirstOrDefault(reference => reference.Name == "netstandard");
        if (netstandard == null) return;
        foreach (TypeReference type in module.GetTypeReferences().Where(type => type.Scope == netstandard).ToList())
        {
            if (!homes.TryGetValue(type.FullName, out AssemblyNameReference? home)) continue;
            AssemblyNameReference? reference = module.AssemblyReferences.FirstOrDefault(known => known.Name == home.Name);
            if (reference == null) module.AssemblyReferences.Add(reference = new AssemblyNameReference(home.Name, home.Version));
            type.Scope = reference;
        }
        module.AssemblyReferences.Remove(netstandard);
    }

    /// <summary>Drops members whose types the generator does not know, and all code.</summary>
    static void Simplify(TypeDefinition type, HashSet<string> known)
    {
        bool Unknown(TypeReference? used) => used switch
        {
            null or GenericParameter => false,
            FunctionPointerType => true,
            GenericInstanceType generic => Unknown(generic.ElementType) || generic.GenericArguments.Any(Unknown),
            TypeSpecification wrapped => Unknown(wrapped.ElementType),
            _ => used.Scope is AssemblyNameReference home && !known.Contains(home.Name),
        };

        foreach (MethodDefinition method in type.Methods.ToList())
        {
            method.ReturnType = Plain(method.ReturnType);
            foreach (ParameterDefinition parameter in method.Parameters) parameter.ParameterType = Plain(parameter.ParameterType);
            if (Unknown(method.ReturnType) || method.Parameters.Any(parameter => Unknown(parameter.ParameterType)))
            {
                type.Methods.Remove(method);
            }
            else if (method.HasBody)
            {
                method.Body = new MethodBody(method);
                method.Body.GetILProcessor().Emit(OpCodes.Ldnull);
                method.Body.GetILProcessor().Emit(OpCodes.Throw);
            }
        }
        foreach (PropertyDefinition property in type.Properties.ToList())
        {
            property.PropertyType = Plain(property.PropertyType);
            if (!type.Methods.Contains(property.GetMethod ?? property.SetMethod)) type.Properties.Remove(property);
        }
        foreach (EventDefinition happening in type.Events.Where(happening => !type.Methods.Contains(happening.AddMethod)).ToList())
        {
            type.Events.Remove(happening);
        }
        foreach (FieldDefinition field in type.Fields.ToList())
        {
            field.FieldType = Plain(field.FieldType);
            if (Unknown(field.FieldType)) type.Fields.Remove(field);
        }
    }

    /// <summary>Without markers such as <c>in</c> and <c>volatile</c>.</summary>
    static TypeReference Plain(TypeReference type) => type switch
    {
        IModifierType marked => Plain(marked.ElementType),
        ByReferenceType reference => new ByReferenceType(Plain(reference.ElementType)),
        _ => type,
    };
}

using System.Collections.Generic;

namespace Sona.Unity;

/// <summary>Everybody whom a game shows at the moment, as far as they can wear an avatar.</summary>
public sealed class Cast
{
    readonly Dictionary<(int, int), Character> known = new();
    readonly HashSet<(int, int)> here = new();
    readonly List<(int, int)> gone = new();

    /// <summary>Call every frame for everybody who is there. <paramref name="who"/> is the id of an object of the game, and
    /// <paramref name="part"/> tells apart what belongs to the same one, for example a body and the arms in first person. Returns null for
    /// somebody new, who then has to be added.</summary>
    public Character? Find(int who, int part)
    {
        here.Add((who, part));
        return known.TryGetValue((who, part), out Character? character) && !character.Gone ? character : null;
    }

    public Character Add(int who, int part, Character character)
    {
        if (known.TryGetValue((who, part), out Character? former)) former.Dispose();
        return known[(who, part)] = character;
    }

    /// <summary>Call at the end of every frame. Who was not asked for has left.</summary>
    public void Sweep()
    {
        foreach ((int, int) key in known.Keys)
        {
            if (!here.Contains(key)) gone.Add(key);
        }
        foreach ((int, int) key in gone)
        {
            known[key].Dispose();
            known.Remove(key);
        }
        gone.Clear();
        here.Clear();
    }
}

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;

namespace Sona.Unity;

/// <summary>Reads the engine's JSON into dictionaries, lists, strings, doubles and booleans. Games ship no parser that all of them share.</summary>
sealed class Json
{
    readonly string text;
    int at;

    Json(string text) => this.text = text;

    public static Dictionary<string, object?> Parse(string text) => (Dictionary<string, object?>)new Json(text).Value()!;

    public static string Write(object? value) => value switch
    {
        null => "null",
        Dictionary<string, object?> fields => "{" + string.Join(",", fields.Select(field => $"{Quote(field.Key)}:{Write(field.Value)}")) + "}",
        List<object?> items => "[" + string.Join(",", items.Select(Write)) + "]",
        bool on => on ? "true" : "false",
        string words => Quote(words),
        _ => Convert.ToString(value, CultureInfo.InvariantCulture)!,
    };

    static string Quote(string words)
    {
        var quoted = new StringBuilder("\"");
        foreach (char c in words)
        {
            quoted.Append(c is '"' or '\\' ? "\\" + c : c < ' ' ? $"\\u{(int)c:x4}" : c.ToString());
        }
        return quoted.Append('"').ToString();
    }

    object? Value()
    {
        switch (Peek())
        {
            case '{':
                var fields = new Dictionary<string, object?>();
                Each('}', () =>
                {
                    string name = Text();
                    Expect(':');
                    fields[name] = Value();
                });
                return fields;
            case '[':
                var items = new List<object?>();
                Each(']', () => items.Add(Value()));
                return items;
            case '"':
                return Text();
            case 't':
                at += 4;
                return true;
            case 'f':
                at += 5;
                return false;
            case 'n':
                at += 4;
                return null;
            default:
                int start = at;
                while (at < text.Length && "+-.0123456789eE".IndexOf(text[at]) >= 0) at++;
                return double.Parse(text.Substring(start, at - start), CultureInfo.InvariantCulture);
        }
    }

    void Each(char end, Action read)
    {
        at++;
        while (Peek() != end)
        {
            read();
            if (Peek() == ',') at++;
        }
        at++;
    }

    string Text()
    {
        Expect('"');
        var result = new StringBuilder();
        while (text[at] != '"')
        {
            char c = text[at++];
            if (c != '\\')
            {
                result.Append(c);
                continue;
            }
            c = text[at++];
            if (c == 'u')
            {
                c = (char)int.Parse(text.Substring(at, 4), NumberStyles.HexNumber);
                at += 4;
            }
            else
            {
                c = c switch { 'n' => '\n', 't' => '\t', 'r' => '\r', 'b' => '\b', 'f' => '\f', _ => c };
            }
            result.Append(c);
        }
        at++;
        return result.ToString();
    }

    char Peek()
    {
        while (char.IsWhiteSpace(text[at])) at++;
        return text[at];
    }

    void Expect(char c)
    {
        if (Peek() != c) throw new FormatException($"expected {c} at {at}");
        at++;
    }
}

// The .NET part of the comparison, with the commands of ../src/main.rs.
//
//   clean <library> <from> <to>   sanitize the drawings of a directory into another
//   time <library> <from>         print how long it takes, once they are in memory

using System.Diagnostics;
using System.Text;
using Ganss.Xss;

string[] Allowed(string name) =>
    File.ReadAllText(Path.Combine("..", "allowed", $"{name}.txt")).Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);

Func<string, string> Library(string name)
{
    if (name != "htmlsanitizer")
    {
        throw new ArgumentException($"no library is named {name}");
    }
    var sanitizer = new HtmlSanitizer(new HtmlSanitizerOptions
    {
        AllowedTags = new HashSet<string>(Allowed("elements"), StringComparer.OrdinalIgnoreCase),
        AllowedAttributes = new HashSet<string>([.. Allowed("attributes"), "style"], StringComparer.OrdinalIgnoreCase),
        AllowedCssProperties = new HashSet<string>([.. HtmlSanitizerDefaults.AllowedCssProperties, .. Allowed("attributes")], StringComparer.OrdinalIgnoreCase),
        AllowedSchemes = new HashSet<string>(HtmlSanitizerDefaults.AllowedSchemes),
        UriAttributes = new HashSet<string>(["href", "xlink:href"]),
    });
    return svg => sanitizer.Sanitize(svg);
}

var sanitize = Library(args[1]);
string Clean(string svg)
{
    try
    {
        return sanitize(svg);
    }
    catch (Exception)
    {
        return "";
    }
}

var paths = Directory.GetFiles(args[2], "*.svg").Order(StringComparer.Ordinal).ToArray();
var drawings = paths.Select(path => File.ReadAllText(path, Encoding.UTF8)).ToArray();

if (args[0] == "clean")
{
    Directory.CreateDirectory(args[3]);
    foreach (var (path, svg) in paths.Zip(drawings))
    {
        var result = Clean(svg);
        if (result != "")
        {
            File.WriteAllText(Path.Combine(args[3], Path.GetFileName(path)), result);
        }
    }
    return;
}

TimeSpan Round()
{
    var start = Stopwatch.GetTimestamp();
    foreach (var svg in drawings)
    {
        Clean(svg);
    }
    return Stopwatch.GetElapsedTime(start);
}

// The best of the rounds that fit in three seconds, after three to warm up: it compiles as it goes.
for (var warm = 0; warm < 3; warm++)
{
    Round();
}
var best = TimeSpan.MaxValue;
var watch = Stopwatch.StartNew();
while (watch.Elapsed.TotalSeconds < 3)
{
    var round = Round();
    best = round < best ? round : best;
}
var size = drawings.Sum(svg => (long)Encoding.UTF8.GetByteCount(svg));
Console.WriteLine($"{size / 1e6 / best.TotalSeconds:F1} MB/s, {best.TotalMicroseconds / drawings.Length:F1} µs a drawing");

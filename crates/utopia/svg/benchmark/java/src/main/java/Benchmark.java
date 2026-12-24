import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.function.UnaryOperator;
import org.jsoup.Jsoup;
import org.jsoup.nodes.Document;
import org.jsoup.safety.Safelist;
import org.owasp.html.HtmlPolicyBuilder;

/**
 * The Java part of the comparison, with the commands of {@code ../src/main.rs}.
 *
 * <pre>
 * clean &lt;library&gt; &lt;from&gt; &lt;to&gt;   sanitize the drawings of a directory into another
 * time &lt;library&gt; &lt;from&gt;         print how long it takes, once they are in memory
 * </pre>
 */
public final class Benchmark {
    private static String[] allowed(String name) throws IOException {
        return Files.readString(Path.of("..", "allowed", name + ".txt")).trim().split("\\s+");
    }

    private static UnaryOperator<String> library(String name) throws IOException {
        return switch (name) {
            case "jsoup" -> jsoup();
            case "java-html-sanitizer" -> new HtmlPolicyBuilder()
                    .allowElements(allowed("elements"))
                    .allowWithoutAttributes(allowed("elements"))
                    .allowAttributes(allowed("attributes")).globally()
                    .allowStandardUrlProtocols()
                    .toFactory()::sanitize;
            default -> throw new IllegalArgumentException("no library is named " + name);
        };
    }

    private static UnaryOperator<String> jsoup() throws IOException {
        Safelist safelist = new Safelist()
                .addTags(allowed("elements"))
                .addAttributes(":all", allowed("attributes"))
                .addProtocols(":all", "href", "#", "http", "https", "mailto")
                .addProtocols(":all", "xlink:href", "#", "http", "https", "mailto");
        Document.OutputSettings settings = new Document.OutputSettings().prettyPrint(false);
        return svg -> Jsoup.clean(svg, "", safelist, settings);
    }

    private static String clean(UnaryOperator<String> sanitize, String svg) {
        try {
            return sanitize.apply(svg);
        } catch (RuntimeException exception) {
            return "";
        }
    }

    private static long round(UnaryOperator<String> sanitize, List<String> drawings) {
        long start = System.nanoTime();
        for (String svg : drawings) {
            clean(sanitize, svg);
        }
        return System.nanoTime() - start;
    }

    public static void main(String[] arguments) throws IOException {
        UnaryOperator<String> sanitize = library(arguments[1]);
        List<Path> paths;
        try (var files = Files.list(Path.of(arguments[2]))) {
            paths = files.filter(path -> path.toString().endsWith(".svg")).sorted().toList();
        }
        List<String> drawings = new ArrayList<>();
        long size = 0;
        for (Path path : paths) {
            byte[] svg = Files.readAllBytes(path);
            size += svg.length;
            drawings.add(new String(svg, StandardCharsets.UTF_8));
        }
        if (arguments[0].equals("clean")) {
            Path to = Files.createDirectories(Path.of(arguments[3]));
            for (int index = 0; index < drawings.size(); index++) {
                String result = clean(sanitize, drawings.get(index));
                if (!result.isEmpty()) {
                    Files.writeString(to.resolve(paths.get(index).getFileName()), result);
                }
            }
            return;
        }
        // The best of the rounds that fit in three seconds, after three to warm up: it compiles as it goes.
        for (int warm = 0; warm < 3; warm++) {
            round(sanitize, drawings);
        }
        long best = Long.MAX_VALUE;
        long start = System.nanoTime();
        while (System.nanoTime() - start < 3_000_000_000L) {
            best = Math.min(best, round(sanitize, drawings));
        }
        System.out.printf("%.1f MB/s, %.1f µs a drawing%n", size * 1e3 / best, best / 1e3 / drawings.size());
    }
}

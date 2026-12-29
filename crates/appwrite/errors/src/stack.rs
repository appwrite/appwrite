//! A function's or a site's error output read back into an exception chain.
//!
//! Appwrite captures what a runtime wrote to stderr when an execution failed, as text. Each runtime
//! prints the error it caught its own way: Node, Bun and Deno print V8's `error.stack`, Python a
//! traceback, PHP `getTraceAsString()`, Dart the error and its `StackTrace`, Ruby `full_message`,
//! Go a panic. The last error in the text is the one read; what was logged before it is left out.

use crate::event::{Event, Exception, Frame, Mechanism, Stacktrace};

/// Where Open Runtimes puts the deployed code. The runtime's own server sits next to it.
const FUNCTION: &str = "/usr/local/server/src/function/";
const SERVER: &str = "/usr/local/server/";
/// Paths of installed packages and standard libraries, which are not the user's code.
const LIBRARIES: &[&str] = &[
    "node_modules/",
    "site-packages/",
    "dist-packages/",
    "/vendor/",
    "/.pub-cache/",
    "/gems/",
    "/usr/local/go/",
    "/usr/local/lib/",
    "/usr/lib/",
];
/// How Python joins the tracebacks of a chained exception.
const CHAINED: &[&str] = &[
    "During handling of the above exception, another exception occurred:",
    "The above exception was the direct cause of the following exception:",
];
/// Reads a runtime's error output, as lines.
type Parser = fn(&[&str]) -> Vec<Exception>;
const PARSERS: &[Parser] = &[javascript, python, php, ruby, dart, go];

/// Turns the error output an auto-captured event carries as its `message` into its exception
/// chain. The message is cleared once a trace is read from it; an SDK's exception is kept.
pub fn expand(event: &mut Event) {
    if event.resource_type.is_empty() || !event.exception.is_empty() {
        return;
    }
    let mut chain = parse(&event.platform, &event.message);
    let Some(raised) = chain.last_mut() else {
        return;
    };
    raised.mechanism = Some(Mechanism { kind: "execution".to_owned(), handled: Some(false), synthetic: None });
    event.exception = chain;
    event.message.clear();
}

/// The last error in `text`, oldest cause first, as the runtime named by `platform` (`node`,
/// `python`, or a runtime such as `node-22`) prints it. Empty when the text holds no trace.
pub fn parse(platform: &str, text: &str) -> Vec<Exception> {
    let lines: Vec<&str> = text.lines().collect();
    let parser: Parser = match platform.split('-').next().unwrap_or_default() {
        "node" | "bun" | "deno" | "javascript" => javascript,
        "python" | "pypy" => python,
        "php" => php,
        "ruby" => ruby,
        "dart" | "flutter" => dart,
        "go" => go,
        _ => return PARSERS.iter().map(|parser| parser(&lines)).find(|chain| !chain.is_empty()).unwrap_or_default(),
    };
    parser(&lines)
}

/// V8's `error.stack`: `Type: message`, then `    at function (file:line:column)` lines,
/// innermost first.
fn javascript(lines: &[&str]) -> Vec<Exception> {
    let Some((first, last)) = last_block(lines, |line| line.trim_start().starts_with("at ")) else {
        return Vec::new();
    };
    let mut frames: Vec<Frame> = lines[first..=last]
        .iter()
        .map(|line| {
            let call = line.trim().trim_start_matches("at ").trim_start_matches("async ");
            let (function, place) = match call.strip_suffix(')').and_then(|call| call.split_once(" (")) {
                Some((function, place)) => (function, place),
                None => ("", call),
            };
            let (file, line, column) = location(place);
            frame(file, function, line, column)
        })
        .collect();
    frames.reverse();
    let header = header(lines, first, &["Stack trace:"]);
    let header = header.trim_start_matches("error: ").trim_start_matches("Uncaught (in promise) ");
    let (kind, value) = kind_and_value(header.trim_start_matches("Uncaught "));
    vec![exception(if kind.is_empty() { "Error" } else { kind }, value, frames)]
}

/// Python's traceback: `  File "file", line N, in function` and its source line per frame,
/// outermost first, then `Type: message`. A chained exception prints its causes' tracebacks first.
fn python(lines: &[&str]) -> Vec<Exception> {
    let mut chain = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if !lines[at].contains("Traceback (most recent call last):") {
            at += 1;
            continue;
        }
        let previous = lines[..at].iter().rev().map(|line| line.trim()).find(|line| !line.is_empty());
        if !previous.is_some_and(|line| CHAINED.contains(&line)) {
            chain.clear();
        }
        at += 1;
        let mut frames: Vec<Frame> = Vec::new();
        while at < lines.len() && lines[at].starts_with(' ') {
            let line = lines[at].trim();
            at += 1;
            if let Some(rest) = line.strip_prefix("File \"") {
                let (file, rest) = rest.split_once("\", line ").unwrap_or((rest.trim_end_matches('"'), ""));
                let (number, function) = rest.split_once(", in ").unwrap_or((rest, ""));
                frames.push(frame(file, function, number.parse().ok(), None));
            } else if !line.is_empty()
                && !line.chars().all(|c| matches!(c, '^' | '~' | ' '))
                && let Some(last) = frames.last_mut()
                && last.context_line.is_none()
            {
                last.context_line = Some(line.to_owned());
            }
        }
        let (kind, value) = match lines.get(at).map(|line| line.trim()) {
            Some(line) => line.split_once(": ").unwrap_or((line, "")),
            None => ("", ""),
        };
        let (module, kind) = kind.rsplit_once('.').unwrap_or(("", kind));
        let mut raised = exception(kind, value, frames);
        raised.module = module.to_owned();
        chain.push(raised);
        at += 1;
    }
    chain
}

/// PHP's `getTraceAsString()`: `#N file(line): function()` lines, innermost first, after the
/// message. Open Runtimes adds `At file:line`; PHP's own fatal error ends with `thrown in`.
fn php(lines: &[&str]) -> Vec<Exception> {
    let is_entry = |line: &str| {
        let line = line.trim();
        line.strip_prefix('#').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
            && (line.contains("): ") || line.contains("]: ") || line.ends_with("{main}"))
    };
    let Some((first, last)) = last_block(lines, is_entry) else {
        return Vec::new();
    };
    // Each entry is where a function was called from: the code at it runs in the next entry's function.
    let mut calls: Vec<(&str, Option<u32>, &str)> = Vec::new();
    for line in &lines[first..=last] {
        let entry = line.trim().split_once(' ').map_or("", |(_, entry)| entry);
        if entry == "{main}" {
            continue;
        }
        let (place, call) = entry.split_once(": ").unwrap_or(("", entry));
        let function = call.split('(').next().unwrap_or_default();
        let (file, line) = match place.strip_suffix(')').and_then(|place| place.rsplit_once('(')) {
            Some((file, line)) => (file, line.parse().ok()),
            None => (place, None),
        };
        calls.push((file, line, function));
    }
    let header = header(lines, first, &["Stack trace:"]);
    let header = header.trim_start_matches("PHP ").trim_start_matches("Fatal error:").trim();
    let header = header.trim_start_matches("Uncaught ");
    // `Type: message in file:line`, as PHP prints an uncaught exception.
    let (header, thrown) = match header.rsplit_once(" in ") {
        Some((header, place)) if place.starts_with('/') => (header, Some(place)),
        _ => (header, None),
    };
    let thrown = thrown.or_else(|| {
        lines[last + 1..].iter().find_map(|line| line.trim().strip_prefix("At ").filter(|place| place.starts_with('/')))
    });
    let mut frames = Vec::new();
    if let Some(place) = thrown {
        let (file, line) = place.rsplit_once(':').map_or((place, None), |(file, line)| (file, line.parse().ok()));
        frames.push(frame(file, calls.first().map_or("", |call| call.2), line, None));
    }
    for (index, (file, line, _)) in calls.iter().enumerate() {
        frames.push(frame(file, calls.get(index + 1).map_or("{main}", |call| call.2), *line, None));
    }
    frames.reverse();
    let (kind, value) = match header.split_once(": ") {
        Some((kind, value)) if is_name(kind) => (kind, value),
        _ => ("", header),
    };
    vec![exception(kind, value, frames)]
}

/// Ruby's `full_message`: `file:line:in 'function': message (Type)`, then `from file:line:in
/// 'function'` lines, innermost first.
fn ruby(lines: &[&str]) -> Vec<Exception> {
    let Some(first) = lines
        .iter()
        .rposition(|line| ruby_frame(line).is_some_and(|(_, rest)| rest.ends_with(')') && rest.contains(" (")))
    else {
        return Vec::new();
    };
    let Some((top, rest)) = ruby_frame(lines[first]) else {
        return Vec::new();
    };
    let (value, kind) = rest[..rest.len() - 1].rsplit_once(" (").unwrap_or(("", rest));
    let mut frames = vec![top];
    frames.extend(
        lines[first + 1..]
            .iter()
            .take_while(|line| line.trim_start().starts_with("from "))
            .filter_map(|line| ruby_frame(line).map(|(frame, _)| frame)),
    );
    frames.reverse();
    vec![exception(kind, value, frames)]
}

/// A Ruby backtrace line, `file:line:in 'function'`, and what follows the function's name.
fn ruby_frame(line: &str) -> Option<(Frame, &str)> {
    let (place, rest) = line.trim().trim_start_matches("from ").split_once(":in ")?;
    let (function, rest) = rest.strip_prefix(['`', '\''])?.split_once('\'')?;
    let (file, line) = place.rsplit_once(':')?;
    Some((frame(file, function, line.parse().ok(), None), rest.strip_prefix(": ").unwrap_or("")))
}

/// Dart's error and its `StackTrace`: `#N      function (uri:line:column)` lines, innermost first.
fn dart(lines: &[&str]) -> Vec<Exception> {
    let is_frame = |line: &str| {
        let line = line.trim();
        line == "<asynchronous suspension>"
            || line.strip_prefix('#').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                && line.ends_with(')')
                && line.contains(" (")
                && !line.contains("): ")
    };
    let Some((first, last)) = last_block(lines, is_frame) else {
        return Vec::new();
    };
    let mut frames: Vec<Frame> = lines[first..=last]
        .iter()
        .filter_map(|line| {
            let call = line.trim().strip_prefix('#')?.trim_start_matches(|c: char| c.is_ascii_digit()).trim();
            let (function, place) = call.strip_suffix(')')?.split_once(" (")?;
            let (file, line, column) = location(place);
            Some(frame(file, function, line, column))
        })
        .collect();
    frames.reverse();
    let (kind, value) = kind_and_value(header(lines, first, &["Unhandled exception:"]));
    vec![exception(kind, value, frames)]
}

/// A Go panic: `panic: message`, then the panicking goroutine's `function(args)` and
/// `\tfile:line +0x..` line pairs, innermost first.
fn go(lines: &[&str]) -> Vec<Exception> {
    let Some(start) = lines.iter().rposition(|line| line.starts_with("panic: ")) else {
        return Vec::new();
    };
    let value = lines[start].trim_start_matches("panic: ").trim_end_matches(" [recovered]");
    let mut frames = Vec::new();
    if let Some(goroutine) = lines[start..].iter().position(|line| line.starts_with("goroutine ")) {
        let mut at = start + goroutine + 1;
        while at + 1 < lines.len() && !lines[at].trim().is_empty() && lines[at + 1].starts_with('\t') {
            let call = lines[at].trim_start_matches("created by ");
            let call = call.split(" in goroutine ").next().unwrap_or(call);
            let function = match call.strip_suffix(')') {
                Some(call) => call.rsplit_once('(').map_or(call, |(function, _)| function),
                None => call,
            };
            let place = lines[at + 1].split_whitespace().next().unwrap_or_default();
            let (file, line) = place.rsplit_once(':').map_or((place, None), |(file, line)| (file, line.parse().ok()));
            frames.push(frame(file, function, line, None));
            at += 2;
        }
    }
    frames.reverse();
    vec![exception("panic", value, frames)]
}

/// The first and last line of the last run of lines that `is_frame` accepts.
fn last_block(lines: &[&str], is_frame: impl Fn(&str) -> bool) -> Option<(usize, usize)> {
    let last = lines.iter().rposition(|line| is_frame(line))?;
    let first = lines[..last].iter().rposition(|line| !is_frame(line)).map_or(0, |before| before + 1);
    Some((first, last))
}

/// The nearest line above a trace's first frame that says what was raised, past `skip` lines.
fn header<'a>(lines: &[&'a str], first: usize, skip: &[&str]) -> &'a str {
    lines[..first]
        .iter()
        .rev()
        .map(|line| line.trim())
        .find(|line| !line.is_empty() && !skip.contains(line))
        .unwrap_or("")
}

/// `Type: message` as its type and message; a line without a type name is all message.
fn kind_and_value(header: &str) -> (&str, &str) {
    match header.split_once(": ") {
        Some((kind, value)) if is_name(kind) => (kind, value),
        _ => ("", header),
    }
}

/// Whether `text` reads as an error type: `TypeError`, `App\Errors\Missing`, `Bad state`.
fn is_name(text: &str) -> bool {
    text.len() <= 64
        && text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '\\' || c == '_')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '\\' | '$' | ' ' | '(' | ')'))
}

/// `file:line:column`, `file:line` or `file`.
fn location(place: &str) -> (&str, Option<u32>, Option<u32>) {
    let Some((rest, last)) = place.rsplit_once(':').and_then(|(rest, last)| Some((rest, last.parse().ok()?))) else {
        return (place, None, None);
    };
    match rest.rsplit_once(':').and_then(|(file, line)| Some((file, line.parse().ok()?))) {
        Some((file, line)) => (file, Some(line), Some(last)),
        None => (rest, Some(last), None),
    }
}

fn frame(file: &str, function: &str, lineno: Option<u32>, colno: Option<u32>) -> Frame {
    let filename = file.strip_prefix("file://").unwrap_or(file);
    Frame {
        filename: filename.to_owned(),
        abs_path: file.to_owned(),
        function: function.to_owned(),
        lineno,
        colno,
        in_app: Some(in_app(filename)),
        ..Frame::default()
    }
}

fn in_app(file: &str) -> bool {
    if LIBRARIES.iter().any(|library| file.contains(library)) {
        return false;
    }
    if file.contains(SERVER) {
        return file.contains(FUNCTION);
    }
    !(file.is_empty()
        || file.starts_with("node:")
        || file.starts_with("internal/")
        || file.starts_with("dart:")
        || file.starts_with(['<', '['])
        || file == "native")
}

fn exception(kind: &str, value: &str, frames: Vec<Frame>) -> Exception {
    Exception {
        kind: kind.to_owned(),
        value: value.to_owned(),
        stacktrace: (!frames.is_empty()).then_some(Stacktrace { frames }),
        ..Exception::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(exception: &Exception) -> Vec<(&str, &str, Option<u32>, Option<bool>)> {
        let frames = exception.stacktrace.as_ref().map(|s| s.frames.as_slice()).unwrap_or_default();
        frames.iter().map(|f| (f.filename.as_str(), f.function.as_str(), f.lineno, f.in_app)).collect()
    }

    #[test]
    fn node_reads_the_stack_after_what_was_logged() {
        let text = "connecting\nTypeError: Cannot read properties of undefined (reading 'id')\n    at handler (/usr/local/server/src/function/src/main.js:12:21)\n    at async Promise.all (index 0)\n    at async execute (/usr/local/server/src/server.js:240:20)\n    at process.processTicksAndRejections (node:internal/process/task_queues:95:5)";
        let chain = parse("node-22", text);
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].kind, "TypeError");
        assert_eq!(chain[0].value, "Cannot read properties of undefined (reading 'id')");
        let frames = frames(&chain[0]);
        assert_eq!(frames.len(), 4);
        assert_eq!(frames[3], ("/usr/local/server/src/function/src/main.js", "handler", Some(12), Some(true)));
        assert_eq!(frames[1], ("/usr/local/server/src/server.js", "execute", Some(240), Some(false)));
        assert_eq!(frames[0].3, Some(false));
        assert_eq!(chain[0].stacktrace.as_ref().unwrap().frames[3].colno, Some(21));
    }

    #[test]
    fn deno_and_bun_print_v8_stacks_with_urls() {
        let text = "Error: boom\n    at file:///usr/local/server/src/function/main.ts:3:9\n    at Object.default (file:///usr/local/server/src/function/main.ts:2:1)";
        for platform in ["deno", "bun"] {
            let chain = parse(platform, text);
            assert_eq!((chain[0].kind.as_str(), chain[0].value.as_str()), ("Error", "boom"));
            let frames = frames(&chain[0]);
            assert_eq!(frames[1], ("/usr/local/server/src/function/main.ts", "", Some(3), Some(true)));
            assert_eq!(frames[0].1, "Object.default");
        }
        let thrown =
            parse("node", "Uncaught boom without a type\n    at run (/usr/local/server/src/function/a.js:1:1)");
        assert_eq!((thrown[0].kind.as_str(), thrown[0].value.as_str()), ("Error", "boom without a type"));
    }

    #[test]
    fn python_reads_a_chained_traceback_oldest_cause_first() {
        let text = r#"Traceback (most recent call last):
  File "/usr/local/server/src/function/src/main.py", line 4, in load
    return json.loads(body)
  File "/usr/local/lib/python3.12/json/__init__.py", line 346, in loads
    return _default_decoder.decode(s)
json.decoder.JSONDecodeError: Expecting value: line 1 column 1 (char 0)

During handling of the above exception, another exception occurred:

Traceback (most recent call last):
  File "/usr/local/server/src/server.py", line 153, in action
    output = await execute(context)
  File "/usr/local/server/src/function/src/main.py", line 9, in main
    raise ValueError("bad body")
    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
ValueError: bad body
"#;
        let chain = parse("python-3.12", text);
        assert_eq!(chain.len(), 2);
        assert_eq!((chain[0].module.as_str(), chain[0].kind.as_str()), ("json.decoder", "JSONDecodeError"));
        assert_eq!(chain[0].value, "Expecting value: line 1 column 1 (char 0)");
        assert_eq!((chain[1].kind.as_str(), chain[1].value.as_str()), ("ValueError", "bad body"));
        let raised = chain[1].stacktrace.as_ref().unwrap();
        assert_eq!(raised.frames[1].function, "main");
        assert_eq!(raised.frames[1].context_line.as_deref(), Some("raise ValueError(\"bad body\")"));
        assert_eq!(frames(&chain[1])[0].3, Some(false));
        assert_eq!(frames(&chain[0])[1].3, Some(false));

        let alone = parse(
            "python",
            "Traceback (most recent call last):\n  File \"/usr/local/server/src/function/main.py\", line 2, in main\n    x()\nKeyboardInterrupt",
        );
        assert_eq!((alone.len(), alone[0].kind.as_str(), alone[0].value.as_str()), (1, "KeyboardInterrupt", ""));
    }

    #[test]
    fn php_reads_the_open_runtimes_trace() {
        let text = "Order 12 not found\n#0 /usr/local/server/src/function/src/Orders.php(20): Orders->find('12')\n#1 /usr/local/server/src/function/src/index.php(8): Orders->get()\n#2 /usr/local/server/src/server.php(200): {closure}(Object(Context))\n#3 [internal function]: {closure}()\n#4 {main}\nAt /usr/local/server/src/function/src/Orders.php:31";
        let chain = parse("php-8.3", text);
        assert_eq!((chain[0].kind.as_str(), chain[0].value.as_str()), ("", "Order 12 not found"));
        let frames = frames(&chain[0]);
        assert_eq!(frames.len(), 5);
        assert_eq!(frames[4], ("/usr/local/server/src/function/src/Orders.php", "Orders->find", Some(31), Some(true)));
        assert_eq!(frames[3], ("/usr/local/server/src/function/src/Orders.php", "Orders->get", Some(20), Some(true)));
        assert_eq!(frames[2], ("/usr/local/server/src/function/src/index.php", "{closure}", Some(8), Some(true)));
        assert_eq!(frames[1].3, Some(false));
        assert_eq!(frames[0], ("[internal function]", "{main}", None, Some(false)));
    }

    #[test]
    fn php_reads_an_uncaught_fatal_error() {
        let text = "PHP Fatal error:  Uncaught App\\Missing: no user in /usr/local/server/src/function/index.php:5\nStack trace:\n#0 /usr/local/server/src/server.php(200): main(Object(Context))\n#1 {main}\n  thrown in /usr/local/server/src/function/index.php on line 5";
        let chain = parse("php", text);
        assert_eq!((chain[0].kind.as_str(), chain[0].value.as_str()), ("App\\Missing", "no user"));
        assert_eq!(frames(&chain[0])[1], ("/usr/local/server/src/function/index.php", "main", Some(5), Some(true)));
    }

    #[test]
    fn ruby_reads_full_message_and_skips_the_repeated_backtrace() {
        let text = "/usr/local/server/src/function/main.rb:5:in 'Object#main': boom (RuntimeError)\n\tfrom /usr/local/server/src/server.rb:180:in 'block in <main>'\n\n/usr/local/server/src/function/main.rb:5:in 'Object#main'\n/usr/local/server/src/server.rb:180:in 'block in <main>'";
        let chain = parse("ruby-3.4", text);
        assert_eq!((chain[0].kind.as_str(), chain[0].value.as_str()), ("RuntimeError", "boom"));
        let frames = frames(&chain[0]);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1], ("/usr/local/server/src/function/main.rb", "Object#main", Some(5), Some(true)));
        let old = parse(
            "ruby",
            "/usr/local/server/src/function/main.rb:5:in `main': undefined method `x' for nil (NoMethodError)",
        );
        assert_eq!((old[0].kind.as_str(), old[0].value.as_str()), ("NoMethodError", "undefined method `x' for nil"));
    }

    #[test]
    fn dart_reads_the_error_and_its_stack_trace() {
        let text = "Bad state: No element\n#0      List.first (dart:core-patch/growable_array.dart:343:5)\n#1      main (package:function/main.dart:7:22)\n<asynchronous suspension>\n#2      execute (file:///usr/local/server/src/server.dart:146:5)";
        let chain = parse("dart-3.5", text);
        assert_eq!((chain[0].kind.as_str(), chain[0].value.as_str()), ("Bad state", "No element"));
        let frames = frames(&chain[0]);
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[2], ("dart:core-patch/growable_array.dart", "List.first", Some(343), Some(false)));
        assert_eq!(frames[1], ("package:function/main.dart", "main", Some(7), Some(true)));
        assert_eq!(frames[0].3, Some(false));
    }

    #[test]
    fn go_reads_the_panicking_goroutine() {
        let text = "panic: runtime error: index out of range [3] with length 1\n\ngoroutine 7 [running]:\nopenruntimes/handler.Main({0x0, 0x0})\n\t/usr/local/server/src/function/main.go:12 +0x1d\nmain.main()\n\t/usr/local/server/src/server.go:40 +0x2a\nexit status 2";
        let chain = parse("go-1.23", text);
        assert_eq!(
            (chain[0].kind.as_str(), chain[0].value.as_str()),
            ("panic", "runtime error: index out of range [3] with length 1")
        );
        let frames = frames(&chain[0]);
        assert_eq!(
            frames[1],
            ("/usr/local/server/src/function/main.go", "openruntimes/handler.Main", Some(12), Some(true))
        );
        assert_eq!(frames[0], ("/usr/local/server/src/server.go", "main.main", Some(40), Some(false)));
    }

    #[test]
    fn an_unknown_platform_is_read_by_whichever_runtime_matches() {
        let chain = parse("", "ValueError: x\n    at f (/usr/local/server/src/function/a.js:1:1)");
        assert_eq!(chain[0].kind, "ValueError");
        assert!(parse("static", "Execution timed out.").is_empty());
        assert!(parse("node", "").is_empty());
    }

    #[test]
    fn expand_moves_the_output_into_the_exception() {
        let mut event = Event {
            platform: "node".into(),
            message: "Error: boom\n    at main (/usr/local/server/src/function/index.js:2:9)".into(),
            resource_type: "function".into(),
            ..Event::default()
        };
        expand(&mut event);
        assert!(event.message.is_empty());
        assert_eq!(event.exception[0].value, "boom");
        assert_eq!(event.exception[0].mechanism.as_ref().unwrap().handled, Some(false));

        let mut plain =
            Event { message: "Execution timed out.".into(), resource_type: "site".into(), ..Event::default() };
        expand(&mut plain);
        assert_eq!((plain.message.as_str(), plain.exception.len()), ("Execution timed out.", 0));

        let mut sdk = Event { platform: "node".into(), message: event.exception[0].value.clone(), ..Event::default() };
        sdk.message.push_str("\n    at f (a.js:1:1)");
        expand(&mut sdk);
        assert!(sdk.exception.is_empty());
    }
}

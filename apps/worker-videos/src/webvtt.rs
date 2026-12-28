//! WebVTT, the only format captions are served in: SubRip is turned into it, and what calls itself
//! WebVTT is checked.
//!
//! SubRip is read as strictly as PHP's `captioning/captioning` reads it, so a file one worker
//! accepts is accepted by the other.

use crate::failure::{Error, Kind, Result};

const BOM: &str = "\u{feff}";

/// The WebVTT of a SubRip file.
pub fn from_subrip(bytes: &[u8]) -> Result<String> {
    convert(bytes).map_err(|detail| Error::Rejected {
        kind: Kind::CaptionNotValid,
        message: format!("Caption is not a valid SubRip (.srt) or WebVTT (.vtt) file: {detail}"),
        run: None,
    })
}

/// Requires the WebVTT signature: an optional byte order mark, `WEBVTT`, and then nothing, a space, a
/// tab or a line break.
pub fn check(bytes: &[u8]) -> Result<()> {
    let refuse =
        |message: &str| Err(Error::Rejected { kind: Kind::CaptionNotValid, message: message.to_owned(), run: None });
    if bytes.is_empty() {
        return refuse("Caption file is empty");
    }
    let text = bytes.strip_prefix(BOM.as_bytes()).unwrap_or(bytes);
    match text.strip_prefix(b"WEBVTT") {
        Some([] | [b' ' | b'\t' | b'\n' | b'\r', ..]) => Ok(()),
        _ => refuse("Caption file is not WebVTT"),
    }
}

/// What a line of a SubRip file is read as.
enum Expect {
    Order,
    Time,
    Text { start: u64, end: u64, lines: Vec<String> },
}

fn convert(bytes: &[u8]) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("Could not read file content".to_owned());
    }
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix(BOM).unwrap_or(&text);
    let ending = ending(text).ok_or("Invalid header")?;
    let lines: Vec<&str> = text.split(ending).collect();

    let mut vtt = String::from("WEBVTT\n\n");
    let mut order = 1;
    let mut last = 0;
    let mut expect = Expect::Order;
    for (number, &line) in lines.iter().enumerate() {
        expect = match expect {
            Expect::Order => {
                let index = line.trim_end_matches(' ');
                if index.is_empty() || !digits(index) {
                    return Err(format!("Expected subtitle order index at line {number}"));
                }
                if index.parse() != Ok(order) {
                    return Err(format!("Invalid subtitle order index: {index} at line {number}"));
                }
                Expect::Time
            }
            Expect::Time => {
                let (start, end) = line
                    .split_once(" --> ")
                    .filter(|(_, end)| !end.contains(" --> "))
                    .ok_or_else(|| format!("Invalid timestamp delimiter at line {number}"))?;
                let start = milliseconds(start.trim())
                    .ok_or_else(|| format!("Invalid start timestamp format {} at line {number}", start.trim()))?;
                let end = milliseconds(end.trim())
                    .ok_or_else(|| format!("Invalid end timestamp format {} at line {number}", end.trim()))?;
                if start < last {
                    return Err(format!("Starting time invalid: {} at line {number}", subrip_time(start)));
                }
                if end <= start {
                    return Err(format!("Ending time invalid: {} at line {number}", subrip_time(end)));
                }
                Expect::Text { start, end, lines: Vec::new() }
            }
            Expect::Text { start, end, lines: mut cue } => {
                let next = lines.get(number + 1);
                cue.push(untagged(line).trim().to_owned());
                // A blank line ends the cue unless another follows it.
                if next.is_some() && !(line.is_empty() && next.is_some_and(|next| !next.is_empty())) {
                    Expect::Text { start, end, lines: cue }
                } else {
                    vtt.push_str(&format!("{} --> {}\n", timecode(start), timecode(end)));
                    // A blank line inside a WebVTT cue would end it.
                    let cue: Vec<&str> = cue.iter().map(String::as_str).filter(|line| !line.is_empty()).collect();
                    vtt.push_str(&cue.join("\n"));
                    vtt.push_str("\n\n");
                    order += 1;
                    last = end;
                    Expect::Order
                }
            }
        };
    }
    if matches!(expect, Expect::Text { .. }) {
        return Err(format!("Missing subtitle text at line {}", lines.len()));
    }
    Ok(vtt)
}

/// The line ending after the first cue's number, which the whole file is read with.
fn ending(text: &str) -> Option<&'static str> {
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == text.len() {
        return None;
    }
    let rest = rest.trim_start_matches(' ');
    ["\r\n", "\r", "\n"].into_iter().find(|ending| rest.starts_with(ending))
}

fn digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `H:M:S`, with one or two digits each and up to three of a fraction after a comma.
fn milliseconds(time: &str) -> Option<u64> {
    let (clock, fraction) = time.split_once(',').map_or((time, None), |(clock, fraction)| (clock, Some(fraction)));
    let mut parts = clock.split(':').map(|part| {
        let sound = (1..=2).contains(&part.len()) && digits(part);
        if sound { part.parse::<u64>().ok() } else { None }
    });
    let (hours, minutes, seconds) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    let fraction = match fraction {
        None => 0,
        Some(fraction) if (1..=3).contains(&fraction.len()) && digits(fraction) => {
            format!("{fraction:0<3}").parse().ok()?
        }
        Some(_) => return None,
    };
    Some(((hours * 60 + minutes) * 60 + seconds) * 1000 + fraction)
}

fn subrip_time(milliseconds: u64) -> String {
    timecode(milliseconds).replace('.', ",")
}

fn timecode(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}.{:03}", seconds % 60, milliseconds % 1000)
}

/// `line` without the `{\an8}` tags some SubRip files borrow from SubStation Alpha.
fn untagged(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, tag)) = rest.split_once('{') {
        out.push_str(before);
        match tag.split_once('}') {
            Some((inside, after)) if !inside.is_empty() => rest = after,
            _ => {
                out.push('{');
                rest = tag;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(subrip: &str) -> String {
        from_subrip(subrip.as_bytes()).unwrap_err().to_string()
    }

    /// The output is what `captioning/captioning` writes for the same file.
    #[test]
    fn subrip_becomes_webvtt() {
        let subrip = "1\n00:00:01,000 --> 00:00:02,500\nHello\n<i>world</i>\n\n\
                      2 \n0:0:3 --> 00:00:04,5\n{\\an8}Up here\n\n";
        let expected = "WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nHello\n<i>world</i>\n\n\
                        00:00:03.000 --> 00:00:04.500\nUp here\n\n";
        assert_eq!(from_subrip(subrip.as_bytes()).unwrap(), expected);
        assert_eq!(from_subrip(subrip.replace('\n', "\r\n").as_bytes()).unwrap(), expected);
        assert_eq!(from_subrip(format!("{BOM}{subrip}").as_bytes()).unwrap(), expected);
        check(expected.as_bytes()).unwrap();
    }

    #[test]
    fn a_broken_subrip_file_says_where() {
        for (subrip, detail) in [
            ("", "Could not read file content"),
            ("just text", "Invalid header"),
            ("WEBVTT\n\n00:01.000 --> 00:02.000\nHi", "Invalid header"),
            ("2\n00:00:01,000 --> 00:00:02,000\nHi", "Invalid subtitle order index: 2 at line 0"),
            ("1\n00:00:01,000 -> 00:00:02,000\nHi", "Invalid timestamp delimiter at line 1"),
            ("1\n00:00:01.000 --> 00:00:02,000\nHi", "Invalid start timestamp format 00:00:01.000 at line 1"),
            ("1\n00:00:02,000 --> 00:00:01,000\nHi", "Ending time invalid: 00:00:01,000 at line 1"),
            (
                "1\n00:00:01,000 --> 00:00:03,000\nHi\n\n2\n00:00:02,000 --> 00:00:04,000\nHo",
                "Starting time invalid: 00:00:02,000 at line 5",
            ),
            ("1\n00:00:01,000 --> 00:00:03,000", "Missing subtitle text at line 2"),
            ("1\n00:00:01,000 --> 00:00:03,000\nHi\n\nHo", "Expected subtitle order index at line 4"),
        ] {
            let expected = format!("Caption is not a valid SubRip (.srt) or WebVTT (.vtt) file: {detail}");
            assert_eq!(refusal(subrip), expected);
        }
    }

    #[test]
    fn webvtt_is_known_by_its_first_line() {
        for sound in ["WEBVTT", "WEBVTT\n\n", "WEBVTT - Title\r\n", "\u{feff}WEBVTT\tnote"] {
            check(sound.as_bytes()).unwrap();
        }
        for broken in ["WEBVTTX", "webvtt\n", "1\n00:00:01,000 --> 00:00:02,000\nHi"] {
            assert_eq!(check(broken.as_bytes()).unwrap_err().to_string(), "Caption file is not WebVTT");
        }
        assert_eq!(check(b"").unwrap_err().to_string(), "Caption file is empty");
    }
}

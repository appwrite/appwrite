//! `Appwrite\Video\Timeline`: the scrubbing timeline's cue file.

/// `withProjectOnThumbnailCues()`: every thumbnail cue with `query` ahead of its `#xywh=`
/// fragment, so a player can fetch it. Older jobs wrote the sheets as `previews/` or `sprites/`.
pub(crate) fn bind_cues(vtt: &str, query: &str) -> String {
    let lines: Vec<String> = vtt
        .split('\n')
        .map(|line| {
            let cue = line.trim_end_matches('\r');
            let Some(sheet) =
                ["previews/", "sprites/", "thumbnails/"].into_iter().find_map(|folder| cue.strip_prefix(folder))
            else {
                return line.to_owned();
            };
            let (sheet, fragment) = sheet.split_at(sheet.find('#').unwrap_or(sheet.len()));
            let separator = if sheet.contains('?') { '&' } else { '?' };
            format!("thumbnails/{sheet}{separator}{query}{fragment}")
        })
        .collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cue_carries_the_binding_ahead_of_its_fragment() {
        for folder in ["previews", "sprites", "thumbnails"] {
            let vtt = format!("WEBVTT\n\n00:00.000 --> 00:01.000\n{folder}/t1#xywh=0,0,160,90\n");
            let bound = "WEBVTT\n\n00:00.000 --> 00:01.000\nthumbnails/t1?project=p1#xywh=0,0,160,90\n";
            assert_eq!(bind_cues(&vtt, "project=p1"), bound);
        }
    }

    #[test]
    fn a_cue_keeps_the_query_it_has_and_loses_its_carriage_return() {
        assert_eq!(
            bind_cues("thumbnails/t1?v=2\r\nNOTE x\r\n", "project=p1"),
            "thumbnails/t1?v=2&project=p1\nNOTE x\r\n"
        );
    }
}

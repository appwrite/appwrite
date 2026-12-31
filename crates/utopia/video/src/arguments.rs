//! Builds the ffmpeg arguments for one packaging job.
//!
//! Everything downstream of the source is decided here, in one command per job.
//! That is what lets one decode feed every rung of the ladder, and what keeps a
//! single master playlist describing all of them.

use crate::format::shape;
use crate::number::decimal;
use crate::output::{Addressing, Dash, Hls, Output};
use crate::watcher::Names;
use crate::{Error, Info, Ladder, Representation, Result, Video};

/// The arguments that follow the source, the path to write included, and what the
/// segments will be called.
pub(crate) fn build(info: &Info, ladder: &Ladder, dir: &str) -> Result<(Vec<String>, Names)> {
    check(ladder)?;

    let job = Job { info, ladder, rungs: rungs(info, ladder), languages: info.languages().collect() };
    if job.rungs.is_empty() && job.languages.is_empty() {
        return Err(Error::unsupported("The source has nothing that the ladder asks for"));
    }
    let mut arguments = job.maps();
    arguments.extend(metadata(info, true));
    arguments.extend(job.streams());
    let target = match &ladder.output {
        Output::Hls(hls) => {
            arguments.extend(job.hls(hls, dir));
            format!("{}_%v.m3u8", hls.layout.name)
        }
        Output::Dash(dash) => {
            job.shaped(dash)?;
            arguments.extend(job.dash(dash));
            dash.manifest.clone()
        }
    };
    arguments.extend(ladder.output.layout().params.iter().cloned());
    arguments.push(format!("{dir}/{target}"));
    Ok((arguments, job.names()))
}

/// Drops what the source says about itself, and names its languages again.
///
/// Whoever made the source wrote its metadata. The dash muxer copies some of it into
/// the manifest without escaping it, where it could add segments of its own, and the
/// rest may hold what is not meant to be published, such as where a video was shot.
///
/// Without `sound` the output has no audio streams to name a language on.
pub(crate) fn metadata(info: &Info, sound: bool) -> Vec<String> {
    let mut arguments = vec!["-map_metadata".to_owned(), "-1".to_owned()];
    let languages = info.languages().enumerate().filter(|_| sound);
    for (track, language) in languages.filter(|(_, language)| !language.is_empty()) {
        arguments.extend([format!("-metadata:s:a:{track}"), format!("language={language}")]);
    }
    arguments
}

/// Representations that produce a video stream.
pub(crate) fn rungs<'a>(info: &Info, ladder: &'a Ladder) -> Vec<&'a Representation> {
    ladder.representations.iter().filter(|rung| info.video.is_some() && rung.scaled()).collect()
}

/// Refuses a ladder no packager could make a package of.
pub(crate) fn check(ladder: &Ladder) -> Result<()> {
    let Ladder { format, representations, output } = ladder;
    if representations.is_empty() {
        return Err(Error::unsupported("At least one representation is required"));
    }
    for (at, rung) in representations.iter().enumerate() {
        if representations[..at].iter().any(|other| other.name == rung.name) {
            return Err(Error::input(format!("Representation name \"{}\" is used more than once", rung.name)));
        }
    }
    if format.dash_only() && !matches!(output, Output::Dash(dash) if dash.master.is_none()) {
        return Err(Error::unsupported(format!("{} cannot carry {}; supported: dash", output.kind(), format.codec())));
    }
    if format.copies() {
        return Err(Error::unsupported(
            "Stream copy cannot build an adaptive package: every video representation is filtered to its requested \
             size, and filtering cannot be combined with codec copy",
        ));
    }
    // A cut can only land on a keyframe, so keyframes further apart than a segment
    // cannot produce segments of the length that was asked for. The muxer would
    // carry on regardless and write longer ones.
    let segment = output.layout().segment;
    if [Some(segment), format.interval()].into_iter().flatten().any(|length| length < 0.001) {
        return Err(Error::input("Segments and keyframes must be at least a millisecond apart"));
    }
    if let Some(interval) = format.interval()
        && interval > segment
    {
        return Err(Error::unsupported(format!(
            "A keyframe every {}s cannot cut {}s segments; segments start on keyframes, so the keyframe interval has \
             to be the segment length or a fraction of it",
            decimal(interval),
            decimal(segment),
        )));
    }
    Ok(())
}

struct Job<'a> {
    info: &'a Info,
    ladder: &'a Ladder,
    rungs: Vec<&'a Representation>,
    /// The language of each audio stream to carry through, tagged or not: a track
    /// without a language is still a track, and dropping it would lose a dub the
    /// source actually carried.
    languages: Vec<&'a str>,
}

impl Job<'_> {
    /// Each video rung reads the same source stream, and every audio track is
    /// carried once.
    fn maps(&self) -> Vec<String> {
        let video = self.rungs.iter().map(|_| self.info.picture());
        let audio = (0..self.languages.len()).map(|track| format!("0:a:{track}"));
        video.chain(audio).flat_map(|stream| ["-map".to_owned(), stream]).collect()
    }

    /// Codec arguments plus the per-rung sizing and rate control.
    fn streams(&self) -> Vec<String> {
        let Ladder { format, output, .. } = self.ladder;
        let (video, audio) = (!self.rungs.is_empty(), !self.languages.is_empty());
        let stretched = self.info.video.as_ref().is_some_and(Video::stretched);

        // The segment length doubles as the keyframe cadence unless the caller named
        // one, so a ladder packaged with the defaults is still cut on keyframes.
        let mut arguments = format.arguments(video, audio, Some(output.layout().segment));
        for (at, rung) in self.rungs.iter().enumerate() {
            arguments.extend([
                format!("-filter:v:{at}"),
                rung.filter(stretched),
                format!("-b:v:{at}"),
                format!("{}k", rung.video),
                format!("-maxrate:v:{at}"),
                format!("{}k", rung.maxrate),
                format!("-bufsize:v:{at}"),
                format!("{}k", rung.bufsize),
            ]);
        }
        arguments
    }

    /// One hls muxer covering every rung.
    fn hls(&self, hls: &Hls, dir: &str) -> Vec<String> {
        let base = &hls.layout.name;
        let (container, extension) = if hls.fragmented { ("fmp4", "m4s") } else { ("mpegts", "ts") };
        let mut arguments: Vec<String> = vec![
            "-f".into(),
            "hls".into(),
            "-hls_time".into(),
            decimal(hls.layout.segment),
            "-hls_list_size".into(),
            "0".into(),
            "-hls_playlist_type".into(),
            "vod".into(),
            "-hls_segment_type".into(),
            container.into(),
            "-hls_segment_filename".into(),
            format!("{dir}/{base}_%v_%04d.{extension}"),
        ];
        if hls.fragmented {
            arguments.extend(["-hls_fmp4_init_filename".into(), self.head(hls)]);
        }
        if !hls.url.is_empty() {
            arguments.extend(["-hls_base_url".into(), hls.url.clone()]);
        }
        if !hls.flags.is_empty() {
            arguments.extend(["-hls_flags".into(), hls.flags.join("+")]);
        }
        arguments.extend(["-master_pl_name".into(), hls.master.clone(), "-var_stream_map".into(), self.variants()]);
        arguments
    }

    /// What the initialisation segments are called. The muxer leaves `%v` as it stands
    /// when there is only one variant, so that one is named here.
    fn head(&self, hls: &Hls) -> String {
        let variants = self.named();
        let variant = if let [only] = &variants[..] { only } else { "%v" };
        format!("{}_{variant}_{}", hls.layout.name, hls.init)
    }

    /// What each variant is called: the video rungs, then the audio tracks.
    fn named(&self) -> Vec<String> {
        let audio = (0..self.languages.len()).map(|track| format!("audio_{track}"));
        self.rungs.iter().map(|rung| rung.name.clone()).chain(audio).collect()
    }

    fn names(&self) -> Names {
        match &self.ladder.output {
            Output::Hls(hls) => {
                let starts: Vec<String> =
                    self.named().iter().map(|variant| format!("{}_{variant}_", hls.layout.name)).collect();
                let inits = starts.iter().filter(|_| hls.fragmented).map(|start| format!("{start}{}", hls.init));
                Names { inits: inits.collect(), segments: starts }
            }
            Output::Dash(dash) => {
                let streams = 0..self.rungs.len() + self.languages.len();
                Names {
                    segments: streams.clone().map(|stream| start(&dash.media_pattern(), stream)).collect(),
                    inits: streams.map(|stream| start(&dash.init_pattern(), stream)).collect(),
                }
            }
        }
    }

    /// Describes each variant, and which audio group the video rungs pull from.
    fn variants(&self) -> String {
        let tracks = &self.languages;
        let group = if tracks.is_empty() { "" } else { ",agroup:audio" };
        let video = self.rungs.iter().enumerate().map(|(at, rung)| format!("v:{at},name:{}{group}", rung.name));
        let audio = tracks.iter().enumerate().map(|(at, language)| {
            let language = if language.is_empty() { String::new() } else { format!(",language:{language}") };
            let default = if at == 0 { ",default:yes" } else { "" };
            format!("a:{at},agroup:audio{language},name:audio_{at}{default}")
        });
        video.chain(audio).collect::<Vec<_>>().join(" ")
    }

    /// One dash muxer covering every rung.
    fn dash(&self, dash: &Dash) -> Vec<String> {
        let flag = |on: bool| if on { "1" } else { "0" }.to_owned();
        let (template, timeline) = match dash.addressing {
            Addressing::Timeline => (true, true),
            Addressing::Number => (true, false),
            Addressing::List => (false, false),
        };
        let mut arguments: Vec<String> = vec![
            "-f".into(),
            "dash".into(),
            "-seg_duration".into(),
            decimal(dash.layout.segment),
            "-use_template".into(),
            flag(template),
            "-use_timeline".into(),
            flag(timeline),
            "-window_size".into(),
            "0".into(),
            "-init_seg_name".into(),
            dash.init_pattern(),
            "-media_seg_name".into(),
            dash.media_pattern(),
            "-adaptation_sets".into(),
            dash.adaptations(self.rungs.len(), self.languages.len()),
        ];
        if let Some(master) = &dash.master {
            // The HLS side of the muxer is skipped unless segments are MP4.
            arguments.extend(["-dash_segment_type".into(), "mp4".into(), "-hls_playlist".into(), "1".into()]);
            arguments.extend(["-hls_master_name".into(), master.clone()]);
        }
        arguments
    }

    /// Every rung of a DASH ladder has to be the same shape.
    ///
    /// All video rungs go into one adaptation set, and the muxer refuses a set
    /// whose members disagree on aspect ratio. It only says so once the command is
    /// running, with no mention of which rungs clashed, so it is checked here. HLS
    /// has no such rule.
    fn shaped(&self, dash: &Dash) -> Result<()> {
        let mut shapes: Vec<(String, Vec<String>)> = Vec::new();
        for rung in &self.rungs {
            let shape = shape(rung.width, rung.height);
            let named = format!("{} ({})", rung.name, rung.resolution());
            match shapes.iter_mut().find(|(known, _)| *known == shape) {
                Some((_, rungs)) => rungs.push(named),
                None => shapes.push((shape, vec![named])),
            }
        }
        if shapes.len() < 2 {
            return Ok(());
        }
        let described: Vec<String> =
            shapes.iter().map(|(shape, rungs)| format!("{shape} → {}", rungs.join(", "))).collect();
        Err(Error::unsupported(format!(
            "{} needs every rung to share one aspect ratio; got {}. Choose sizes that keep the same shape, or package \
             as HLS, which allows a mix.",
            dash.kind(),
            described.join("; "),
        )))
    }
}

/// How the names one output stream is given by a DASH `pattern` start: everything up
/// to the first part that is not the same in all of them.
pub(crate) fn start(pattern: &str, stream: usize) -> String {
    let mut start = String::new();
    for (at, piece) in pattern.split('$').enumerate() {
        match (at % 2 == 1, piece) {
            (false, literal) => start.push_str(literal),
            (true, "") => start.push('$'),
            (true, "RepresentationID") => start.push_str(&stream.to_string()),
            (true, _) => break,
        }
    }
    start
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_tells_how_its_names_start() {
        assert_eq!(start("stream_chunk_$RepresentationID$_$Number%05d$.$ext$", 2), "stream_chunk_2_");
        assert_eq!(start("i_$RepresentationID$.mp4", 0), "i_0.mp4");
        assert_eq!(start("cost$$_$Time$.m4s", 0), "cost$_");
    }
}

//! Builds the ffmpeg arguments for one packaging job.
//!
//! Everything downstream of the source is decided here, in one command per job.
//! That is what lets one decode feed every rung of the ladder, and what keeps a
//! single master playlist describing all of them.

use crate::format::shape;
use crate::number::decimal;
use crate::output::{Dash, Hls, Output};
use crate::{Error, Info, Ladder, Representation, Result, name};

/// The arguments that follow the source, the path to write included.
pub(crate) fn build(info: &Info, ladder: &Ladder, dir: &str) -> Result<Vec<String>> {
    check(ladder)?;

    let job = Job { info, ladder };
    let mut arguments = job.maps();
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
    Ok(arguments)
}

fn check(ladder: &Ladder) -> Result<()> {
    let Ladder { format, representations, output } = ladder;
    if representations.is_empty() {
        return Err(Error::unsupported("At least one representation is required"));
    }
    for (at, rung) in representations.iter().enumerate() {
        if representations[..at].iter().any(|other| other.name == rung.name) {
            return Err(Error::input(format!("Representation name \"{}\" is used more than once", rung.name)));
        }
    }
    if format.dash_only() && output.kind() != "DASH" {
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
}

impl Job<'_> {
    /// Representations that produce a video stream.
    fn rungs(&self) -> Vec<&Representation> {
        if self.info.video.is_none() {
            return Vec::new();
        }
        self.ladder.representations.iter().filter(|rung| rung.scaled()).collect()
    }

    /// The language of each audio stream to carry through, tagged or not: a track
    /// without a language is still a track, and dropping it would lose a dub the
    /// source actually carried.
    fn sound(&self) -> Vec<&str> {
        self.info.audio_tracks.iter().map(|track| name::language(&track.language)).collect()
    }

    /// Each video rung reads the same source stream, and every audio track is
    /// carried once.
    fn maps(&self) -> Vec<String> {
        let video = self.rungs().into_iter().map(|_| "0:v:0".to_owned());
        let audio = (0..self.sound().len()).map(|track| format!("0:a:{track}"));
        video.chain(audio).flat_map(|stream| ["-map".to_owned(), stream]).collect()
    }

    /// Codec arguments plus the per-rung sizing and rate control.
    fn streams(&self) -> Vec<String> {
        let rungs = self.rungs();
        let tracks = self.sound().len();
        let Ladder { format, representations, output } = self.ladder;

        // The segment length doubles as the keyframe cadence unless the caller named
        // one, so a ladder packaged with the defaults is still cut on keyframes.
        let mut arguments = format.arguments(!rungs.is_empty(), tracks > 0, Some(output.layout().segment));
        for (at, rung) in rungs.iter().enumerate() {
            arguments.extend([
                format!("-filter:v:{at}"),
                rung.filter(),
                format!("-b:v:{at}"),
                format!("{}k", rung.video),
                format!("-maxrate:v:{at}"),
                format!("{}k", rung.maxrate),
                format!("-bufsize:v:{at}"),
                format!("{}k", rung.bufsize),
            ]);
        }
        for track in 0..tracks {
            let rung = &representations[track.min(representations.len() - 1)];
            arguments.extend([format!("-b:a:{track}"), format!("{}k", rung.audio)]);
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
            arguments.extend(["-hls_fmp4_init_filename".into(), format!("{base}_%v_{}", hls.init)]);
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

    /// Describes each variant, and which audio group the video rungs pull from.
    fn variants(&self) -> String {
        let tracks = self.sound();
        let group = if tracks.is_empty() { "" } else { ",agroup:audio" };
        let video = self.rungs().into_iter().enumerate().map(|(at, rung)| format!("v:{at},name:{}{group}", rung.name));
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
        let mut arguments: Vec<String> = vec![
            "-f".into(),
            "dash".into(),
            "-seg_duration".into(),
            decimal(dash.layout.segment),
            "-use_template".into(),
            flag(dash.template),
            "-use_timeline".into(),
            flag(dash.timeline),
            "-window_size".into(),
            "0".into(),
            "-init_seg_name".into(),
            dash.init_pattern(),
            "-media_seg_name".into(),
            dash.media_pattern(),
            "-adaptation_sets".into(),
            dash.adaptations(self.rungs().len(), self.sound().len()),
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
        for rung in self.rungs() {
            let shape = shape(i64::from(rung.width), i64::from(rung.height));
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

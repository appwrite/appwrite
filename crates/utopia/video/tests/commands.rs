//! The commands this crate runs, against the ones `utopia-php/video` runs.
//!
//! `fixtures/commands.json` holds the argument list the PHP library handed to
//! ffmpeg for each job below, with the directory it ran in written as `{dir}`.

use std::path::{Path, PathBuf};

use serde_json::Value;
use utopia_video::{
    Access, Dash, Error, FFmpeg, FFprobe, Format, Hls, Ladder, Media, Representation, Result, Thumb, Tile,
};

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

struct Bench {
    dir: tempfile::TempDir,
    php: Value,
}

impl Bench {
    fn new() -> Self {
        let php = serde_json::from_str(&std::fs::read_to_string(fixture("commands.json")).unwrap()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("out")).unwrap();
        Self { dir, php }
    }

    fn out(&self, file: &str) -> PathBuf {
        self.dir.path().join("out").join(file)
    }

    /// A source ffprobe describes as `info`.
    async fn media(&self, info: &str) -> Media {
        let source = self.dir.path().join("source.mp4");
        std::fs::write(&source, "").unwrap();
        std::fs::write(source.with_extension("mp4.json"), self.php["infos"][info].to_string()).unwrap();
        FFprobe::new().binary(fixture("ffprobe")).open(source.to_str().unwrap()).await.unwrap()
    }

    /// ffmpeg was handed what PHP hands it. It wrote nothing, so the job failed.
    fn assert<T: std::fmt::Debug>(&self, job: &str, result: Result<T>) {
        assert!(matches!(result, Err(Error::Runtime(_))), "{job}: {result:?}");
        let handed = std::fs::read_to_string(self.out(".arguments")).unwrap();
        let handed: Vec<&str> = handed.split_terminator('\0').collect();
        let dir = self.dir.path().to_str().unwrap();
        let expected: Vec<String> = self.php["commands"][job]
            .as_array()
            .unwrap()
            .iter()
            .map(|argument| argument.as_str().unwrap().replace("{dir}", dir))
            .collect();
        assert_eq!(handed, expected, "{job}");
    }

    async fn pack(&self, job: &str, info: &str, ffmpeg: FFmpeg, ladder: Ladder) {
        let media = self.media(info).await;
        self.assert(job, ffmpeg.pack(&media, &ladder, &self.out(""), &mut ()).await);
    }
}

fn ffmpeg() -> FFmpeg {
    FFmpeg::new().binary(fixture("ffmpeg"))
}

fn access() -> Access {
    Access::new()
        .protocols(["file", "https", "tls", "tcp"])
        .and_then(|access| access.formats(["mov", "matroska"]))
        .and_then(|access| access.option("request_size", 1_048_576))
        .and_then(|access| access.option("multiple_requests", 1))
        .and_then(|access| access.header("Authorization", "Bearer t"))
        .unwrap()
}

fn rung(width: u32, height: u32, video: u32, audio: u32) -> Representation {
    Representation::new(width, height, video, audio).unwrap()
}

const PARAMS: [&str; 6] = ["-dn", "-sn", "-threads", "4", "-af", "loudnorm=I=-14"];

fn params(more: &[&'static str]) -> Vec<&'static str> {
    [&PARAMS, more].concat()
}

#[utopia_async::test]
async fn packages_are_asked_for_the_way_php_asks() {
    let bench = Bench::new();

    let format = Format::vp9().crf(32).keyframe(2.0).params(params(&["-cpu-used", "4"]));
    let output = Dash::new().template(true).timeline(true).segment(4.0).manifests(false);
    let ladder = Ladder::new(format, output).rung(rung(1280, 720, 2538, 128));
    bench.pack("worker dash", "film", ffmpeg().access(access()), ladder).await;

    let format = Format::hevc().crf(22).keyframe(2.0).params(params(&["-preset", "faster"]));
    let output = Dash::cmaf().template(true).timeline(true).segment(4.0).manifests(false);
    let ladder = Ladder::new(format, output).rung(rung(640, 360, 800, 96));
    bench.pack("worker cmaf", "silent", ffmpeg().access(access()).threads(4), ladder).await;

    let output = Hls::new()
        .fragmented(true)
        .init("head.mp4")
        .and_then(|output| output.master("main.m3u8")?.url("https://cdn/")?.flags(["single_file"])?.name("film"))
        .unwrap()
        .params(["-movflags", "+faststart"]);
    let ladder = Ladder::new(Format::x264(), output)
        .rung(rung(640, 360, 800, 96))
        .rung(rung(1280, 720, 2538, 128).named("hd").unwrap().capped(3000, 4000));
    bench.pack("hls ladder", "film", ffmpeg(), ladder).await;

    let output = Dash::new()
        .template(false)
        .timeline(false)
        .segment(2.5)
        .manifest("m.mpd")
        .and_then(|output| {
            output.init("i_$RepresentationID$.mp4")?.media("s_$Number%03d$.m4s")?.sets("id=0,streams=v id=1,streams=a")
        })
        .unwrap();
    let ladder = Ladder::new(Format::x264(), output).rung(rung(640, 360, 800, 96)).rung(rung(1280, 720, 2538, 128));
    bench.pack("dash listed ladder", "film", ffmpeg(), ladder).await;

    let ladder = Ladder::new(Format::x264(), Dash::cmaf().master("main.m3u8").unwrap())
        .rung(rung(0, 0, 1, 64))
        .rung(rung(0, 0, 1, 96).named("high").unwrap());
    bench.pack("cmaf sound only", "sound", ffmpeg(), ladder).await;
}

#[utopia_async::test]
async fn a_url_is_opened_with_its_options_and_headers() {
    let bench = Bench::new();
    let media = FFprobe::new().binary(fixture("ffprobe")).open("https://example.com/film?sig=x").await.unwrap();

    let format =
        Format::x264().crf(18).bframes(3).keyframe(2.0).params(params(&["-preset", "faster", "-pix_fmt", "yuv420p"]));
    let output = Hls::new().segment(4.0).manifests(false);
    let ladder = Ladder::new(format, output).rung(rung(1280, 720, 2538, 128));
    let result = ffmpeg().access(access()).threads(4).pack(&media, &ladder, &bench.out(""), &mut ()).await;
    bench.assert("worker hls", result);
}

#[utopia_async::test]
async fn single_files_are_asked_for_the_way_php_asks() {
    let bench = Bench::new();
    let film = bench.media("film").await;
    let (file, listener) = (bench.out("a.mp4"), &mut ());
    let size = rung(1280, 720, 2538, 128);

    let format = Format::x264().crf(22);
    bench.assert("encode sized", ffmpeg().threads(2).encode(&film, &format, Some(&size), &file, listener).await);
    bench.assert("encode copy", ffmpeg().encode(&film, &Format::copy(), None, &file, listener).await);

    let still = bench.out("a.jpg");
    let at = Thumb::new().time(1.25).unwrap();
    bench.assert("grab", ffmpeg().grab(&film, &Thumb::new(), &still).await);
    let sized = at.clone().width(0).and_then(|thumb| thumb.quality(4)).unwrap();
    bench.assert("grab at", ffmpeg().grab(&film, &sized, &still).await);
    bench.assert("subtitle", ffmpeg().subtitle(&film, 4, &bench.out("a.vtt"), None).await);
    bench.assert("tile", ffmpeg().tile(&film, &Tile::new(), &bench.out("")).await);

    let sound = bench.media("sound").await;
    bench.assert("encode sound", ffmpeg().encode(&sound, &Format::x264(), None, &bench.out("a.m4a"), listener).await);
    bench.assert("grab cover", ffmpeg().grab(&sound, &at, &still).await);

    let silent = bench.media("silent").await;
    let tile = Tile::new().vtt(false).width(480).and_then(|t| t.grid(4, 4)?.quality(2)?.interval(0.3)?.name("t"));
    bench.assert("tile short", ffmpeg().tile(&silent, &tile.unwrap(), &bench.out("")).await);
}

#[utopia_async::test]
async fn a_job_that_cannot_work_never_reaches_ffmpeg() {
    let bench = Bench::new();
    let film = bench.media("film").await;
    let pack = async |ladder: Ladder| {
        let error = ffmpeg().pack(&film, &ladder, &bench.out(""), &mut ()).await.unwrap_err();
        assert!(matches!(error, Error::Input(_) | Error::Unsupported(_)), "{error:?}");
        error.to_string()
    };
    let ladder = |format, output: Hls| Ladder::new(format, output).rung(rung(640, 360, 800, 96));

    assert_eq!(pack(Ladder::new(Format::x264(), Hls::new())).await, "At least one representation is required");
    assert!(pack(ladder(Format::vp9(), Hls::new())).await.starts_with("HLS cannot carry libvpx-vp9"));
    assert!(pack(ladder(Format::copy(), Hls::new())).await.starts_with("Stream copy cannot build"));
    assert!(
        pack(ladder(Format::x264().keyframe(4.5), Hls::new().segment(4.0)))
            .await
            .starts_with("A keyframe every 4.5s cannot cut 4s segments")
    );
    let twice = ladder(Format::x264(), Hls::new()).rung(rung(320, 360, 400, 96));
    assert_eq!(pack(twice).await, "Representation name \"360p\" is used more than once");
    let mixed = Ladder::new(Format::x264(), Dash::new()).rung(rung(640, 360, 800, 96)).rung(rung(640, 480, 800, 96));
    assert!(pack(mixed).await.contains("got 16:9 → 360p (640x360); 4:3 → 480p (640x480)."));

    let sound = bench.media("sound").await;
    assert!(ffmpeg().tile(&sound, &Tile::new(), &bench.out("")).await.is_err());
    assert!(ffmpeg().subtitle(&film, 1, &bench.out("a.vtt"), None).await.is_err());
    assert!(!Path::new(&bench.out(".arguments")).exists());
}

#[test]
fn an_unusable_way_to_open_a_source_is_rejected() {
    for name in ["a,b", "A", "", "-x"] {
        assert!(Access::new().protocols([name]).is_err(), "{name}");
        assert!(Access::new().option(name, 1).is_err(), "{name}");
    }
    assert!(Access::new().option("request_size", "1 2").is_err());
    assert!(Access::new().header("X Y", "z").is_err());
    let error = Access::new().header("Authorization", "secret\r\nX: y").unwrap_err().to_string();
    assert!(!error.contains("secret"), "{error}");
    assert!(!format!("{:?}", access()).contains("Bearer"));
}

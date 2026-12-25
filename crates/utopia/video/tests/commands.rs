//! The commands this crate runs.
//!
//! `fixtures/commands.json` holds the argument list ffmpeg is handed for each job
//! below, with the directory it runs in written as `{dir}`. They were taken from
//! `utopia-php/video` and differ from it only where the crate's documentation says so.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use utopia_video::{
    Access, Addressing, Dash, Error, FFmpeg, FFprobe, Format, Hls, Ladder, Media, Representation, Result, Thumb, Tile,
};

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

struct Bench {
    dir: tempfile::TempDir,
    fixtures: Value,
}

impl Bench {
    fn new() -> Self {
        let fixtures = serde_json::from_str(&std::fs::read_to_string(fixture("commands.json")).unwrap()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("out")).unwrap();
        Self { dir, fixtures }
    }

    fn out(&self, file: &str) -> PathBuf {
        self.dir.path().join("out").join(file)
    }

    /// A source ffprobe describes as `info`, that may be read as anything.
    async fn media(&self, info: &str) -> Media {
        self.opened(info, Access::unrestricted()).await
    }

    async fn opened(&self, info: &str, access: Access) -> Media {
        let source = self.dir.path().join("source.mp4");
        std::fs::write(&source, "").unwrap();
        std::fs::write(source.with_extension("mp4.json"), self.fixtures["infos"][info].to_string()).unwrap();
        FFprobe::new().binary(fixture("ffprobe")).access(access).open(source.to_str().unwrap()).await.unwrap()
    }

    /// ffmpeg was handed what the fixture holds. It wrote nothing, so the job failed.
    fn assert<T: std::fmt::Debug>(&self, job: &str, result: Result<T>) {
        assert!(matches!(result, Err(Error::Runtime(_))), "{job}: {result:?}");
        let handed = std::fs::read_to_string(self.out(".arguments")).unwrap();
        let handed: Vec<&str> = handed.split_terminator('\0').collect();
        let dir = self.dir.path().to_str().unwrap();
        let expected: Vec<String> = self.fixtures["commands"][job]
            .as_array()
            .unwrap()
            .iter()
            .map(|argument| argument.as_str().unwrap().replace("{dir}", dir))
            .collect();
        assert_eq!(handed, expected, "{job}");
    }

    async fn pack(&self, job: &str, media: Media, ffmpeg: FFmpeg, ladder: Ladder) {
        self.assert(job, ffmpeg.pack(&media, &ladder, &self.out(""), &mut ()).await);
    }
}

fn ffmpeg() -> FFmpeg {
    FFmpeg::new().binary(fixture("ffmpeg"))
}

fn access() -> Access {
    Access::unrestricted()
        .protocols(["file", "https", "tls", "tcp"])
        .and_then(|access| access.formats(["mov", "matroska"]))
        .and_then(|access| access.option("request_size", 1_048_576))
        .and_then(|access| access.option("multiple_requests", 1))
        .and_then(|access| access.header("Authorization", "Bearer t"))
        .unwrap()
}

fn rung(width: u32, height: u32, video: u32) -> Representation {
    Representation::new(width, height, video).unwrap()
}

const PARAMS: [&str; 6] = ["-dn", "-sn", "-threads", "4", "-af", "loudnorm=I=-14"];

fn params(more: &[&'static str]) -> Vec<&'static str> {
    [&PARAMS, more].concat()
}

#[utopia_async::test]
async fn packages_are_asked_for() {
    let bench = Bench::new();

    let format =
        Format::vp9().crf(32).audio_bitrate(128).keyframe(Duration::from_secs(2)).params(params(&["-cpu-used", "4"]));
    let output = Dash::new().segment(Duration::from_secs(4)).manifests(false);
    let ladder = Ladder::new(format, output).rung(rung(1280, 720, 2538));
    bench.pack("worker dash", bench.opened("film", access()).await, ffmpeg(), ladder).await;

    let format = Format::hevc()
        .crf(22)
        .audio_bitrate(96)
        .keyframe(Duration::from_secs(2))
        .params(params(&["-preset", "faster"]));
    let output = Dash::cmaf().segment(Duration::from_secs(4)).manifests(false);
    let ladder = Ladder::new(format, output).rung(rung(640, 360, 800));
    bench.pack("worker cmaf", bench.opened("silent", access()).await, ffmpeg().threads(4), ladder).await;

    let output = Hls::new()
        .fragmented(true)
        .init("head.mp4")
        .and_then(|output| output.master("main.m3u8")?.url("https://cdn/")?.flags(["single_file"])?.name("film"))
        .unwrap()
        .params(["-movflags", "+faststart"]);
    let ladder = Ladder::new(Format::x264().audio_bitrate(128), output)
        .rung(rung(640, 360, 800))
        .rung(rung(1280, 720, 2538).named("hd").unwrap().capped(3000, 4000));
    bench.pack("hls ladder", bench.media("film").await, ffmpeg(), ladder).await;

    let output = Dash::new()
        .addressing(Addressing::List)
        .segment(Duration::from_millis(2500))
        .manifest("m.mpd")
        .and_then(|output| {
            output.init("i_$RepresentationID$.mp4")?.media("s_$Number%03d$.m4s")?.sets("id=0,streams=v id=1,streams=a")
        })
        .unwrap();
    let ladder = Ladder::new(Format::x264(), output).rung(rung(640, 360, 800)).rung(rung(1280, 720, 2538));
    bench.pack("dash listed ladder", bench.media("film").await, ffmpeg(), ladder).await;

    let ladder = Ladder::new(Format::x264().audio_bitrate(64), Dash::cmaf().master("main.m3u8").unwrap())
        .rung(Representation::sound());
    bench.pack("cmaf sound only", bench.media("sound").await, ffmpeg(), ladder).await;

    // Cover art ahead of a film with pixels that are not square.
    let ladder = Ladder::new(Format::x264(), Hls::new().fragmented(true)).rung(rung(640, 480, 800));
    bench.pack("hls stretched", bench.media("stretched").await, ffmpeg(), ladder).await;
}

#[utopia_async::test]
async fn a_url_is_opened_with_its_options_and_headers() {
    let bench = Bench::new();
    let media = FFprobe::new()
        .binary(fixture("ffprobe"))
        .access(access())
        .open("https://example.com/film?sig=x")
        .await
        .unwrap();

    let format = Format::x264()
        .crf(18)
        .bframes(3)
        .audio_bitrate(128)
        .keyframe(Duration::from_secs(2))
        .params(params(&["-preset", "faster", "-pix_fmt", "yuv420p"]));
    let output = Hls::new().segment(Duration::from_secs(4)).manifests(false);
    let ladder = Ladder::new(format, output).rung(rung(1280, 720, 2538));
    let result = ffmpeg().threads(4).pack(&media, &ladder, &bench.out(""), &mut ()).await;
    bench.assert("worker hls", result);
}

#[utopia_async::test]
async fn single_files_are_asked_for() {
    let bench = Bench::new();
    let film = bench.media("film").await;
    let (file, listener) = (bench.out("a.mp4"), &mut ());
    let size = rung(1280, 720, 2538);

    let format = Format::x264().crf(22).audio_bitrate(128);
    bench.assert("encode sized", ffmpeg().threads(2).encode(&film, &format, Some(&size), &file, listener).await);
    bench.assert("encode copy", ffmpeg().encode(&film, &Format::copy(), None, &file, listener).await);

    let still = bench.out("a.jpg");
    let at = Thumb::new().time(Duration::from_millis(1250));
    bench.assert("grab", ffmpeg().grab(&film, &Thumb::new(), &still).await);
    let sized = at.clone().width(0).and_then(|thumb| thumb.quality(4)).unwrap();
    bench.assert("grab at", ffmpeg().grab(&film, &sized, &still).await);
    let captions = [bench.out("a.vtt"), bench.out("b.vtt")];
    bench.assert("subtitles", ffmpeg().subtitles(&film, &[(4, &captions[0]), (4, &captions[1])]).await);
    bench.assert("tile", ffmpeg().tile(&film, &Tile::new(), &bench.out(""), listener).await);

    let sound = bench.media("sound").await;
    bench.assert("encode sound", ffmpeg().encode(&sound, &Format::x264(), None, &bench.out("a.m4a"), listener).await);
    bench.assert("grab cover", ffmpeg().grab(&sound, &at, &still).await);

    let silent = bench.media("silent").await;
    let tile = Tile::new()
        .vtt(false)
        .width(480)
        .and_then(|t| t.grid(4, 4)?.quality(2)?.interval(Duration::from_millis(300))?.name("t"));
    bench.assert("tile short", ffmpeg().tile(&silent, &tile.unwrap(), &bench.out(""), listener).await);

    let stretched = bench.media("stretched").await;
    bench.assert("grab stretched", ffmpeg().grab(&stretched, &at, &bench.out("100%d.jpg")).await);
    bench.assert(
        "tile turned",
        ffmpeg().tile(&bench.media("turned").await, &Tile::new(), &bench.out(""), listener).await,
    );
}

#[utopia_async::test]
async fn sheets_are_made_without_the_filter_an_older_ffmpeg_refuses() {
    let bench = Bench::new();
    let script =
        r#"case "$*" in *-bsf:v*) mv "$dir/.arguments" "$dir/.refused"; exit 234;; *) : > "$dir/sprite1.jpg";; esac"#;
    std::fs::write(bench.out("script"), script).unwrap();
    let sheet = ffmpeg().tile(&bench.media("film").await, &Tile::new(), &bench.out(""), &mut ()).await.unwrap();
    assert_eq!(sheet.images.len(), 1);
    let refused = std::fs::read_to_string(bench.out(".refused")).unwrap();
    assert!(refused.contains("\0-skip_frame\0nokey\0-bsf:v\0noise=drop=not(key)\0-i\0"), "{refused}");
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
    let ladder = |format, output: Hls| Ladder::new(format, output).rung(rung(640, 360, 800));

    assert_eq!(pack(Ladder::new(Format::x264(), Hls::new())).await, "At least one representation is required");
    assert!(pack(ladder(Format::vp9(), Hls::new())).await.starts_with("HLS cannot carry libvpx-vp9"));
    assert!(pack(ladder(Format::copy(), Hls::new())).await.starts_with("Stream copy cannot build"));
    assert!(
        pack(ladder(Format::x264().keyframe(Duration::from_millis(4500)), Hls::new().segment(Duration::from_secs(4))))
            .await
            .starts_with("A keyframe every 4.5s cannot cut 4s segments")
    );
    let twice = ladder(Format::x264(), Hls::new()).rung(rung(320, 360, 400));
    assert_eq!(pack(twice).await, "Representation name \"360p\" is used more than once");
    let mixed = Ladder::new(Format::x264(), Dash::new()).rung(rung(640, 360, 800)).rung(rung(640, 480, 800));
    assert!(pack(mixed).await.contains("got 16:9 → 360p (640x360); 4:3 → 480p (640x480)."));

    assert!(pack(ladder(Format::x264(), Hls::new().segment(Duration::ZERO))).await.contains("at least a millisecond"));

    let refused = async |ffmpeg: FFmpeg, media: &Media, format: Format, size: Option<Representation>, dir: &str| {
        let ladder = Ladder::new(Format::x264(), Hls::new()).rung(size.clone().unwrap_or_else(Representation::sound));
        let packed = ffmpeg.pack(media, &ladder, &bench.out(dir), &mut ()).await.map(drop);
        let encoded = ffmpeg.encode(media, &format, size.as_ref(), &bench.out("a.mp4"), &mut ()).await;
        [packed, encoded].map(|result| result.unwrap_err().to_string())
    };
    let silent = bench.media("silent").await;
    let [packed, encoded] = refused(ffmpeg(), &silent, Format::x264(), Some(Representation::sound()), "").await;
    assert!(packed.contains("nothing that the ladder asks for") && encoded.contains("nothing that was asked for"));
    for error in refused(ffmpeg().tracks(2), &film, Format::x264(), None, "").await {
        assert_eq!(error, "The source has 3 audio tracks; at most 2");
    }
    let [packed, encoded] = refused(ffmpeg(), &film, Format::copy(), Some(rung(640, 360, 800)), "50%").await;
    assert!(packed.contains("percent sign") && encoded.contains("Stream copy cannot change the size"));

    let sound = bench.media("sound").await;
    assert!(ffmpeg().tile(&sound, &Tile::new(), &bench.out(""), &mut ()).await.is_err());
    assert!(ffmpeg().subtitles(&film, &[(1, &bench.out("a.vtt"))]).await.is_err());
    assert!(!Path::new(&bench.out(".arguments")).exists());
}

#[utopia_async::test]
async fn a_source_is_read_as_an_ordinary_container_unless_told_otherwise() {
    let bench = Bench::new();
    let probe = FFprobe::new().binary(fixture("ffprobe"));
    let grab = async |media: Media| {
        let _ = ffmpeg().grab(&media, &Thumb::new(), &bench.out("a.jpg")).await;
        std::fs::read_to_string(bench.out(".arguments")).unwrap().replace('\0', " ")
    };

    let local = grab(bench.opened("film", Access::new()).await).await;
    assert!(local.contains(" -protocol_whitelist file -format_whitelist aac,"), "{local}");
    assert!(local.contains(",matroska,mov,") && !local.contains("hls") && !local.contains("concat"), "{local}");
    let url = grab(probe.open("https://example.com/film?sig=x").await.unwrap()).await;
    assert!(url.contains(" -protocol_whitelist http,https,tls,tcp,httpproxy -format_whitelist aac,"), "{url}");
    let trusted = Access::unrestricted().header("X-Key", "a").and_then(|access| access.header("x-key", "b")).unwrap();
    let any = grab(probe.access(trusted).open("https://example.com/film?sig=x").await.unwrap()).await;
    assert!(!any.contains("whitelist") && any.contains(" -headers x-key: b\r\n -i "), "{any}");
}

#[test]
fn an_unusable_way_to_open_a_source_is_rejected() {
    assert!(Access::new().protocols([""; 0]).is_err());
    assert!(Access::new().formats([""; 0]).is_err());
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

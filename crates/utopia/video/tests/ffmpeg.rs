//! Whole jobs on the real ffmpeg.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use utopia_video::{
    Access, Addressing, Dash, Error, FFmpeg, FFprobe, Format, Hls, Interrupt, Kind, Ladder, Listener, Media, Medium,
    Metadata, Output, Representation, Result, Thumb, Tile, Written,
};

/// Uploads nothing, but takes every segment away as an uploader would.
#[derive(Default)]
struct Shipping(Vec<Written>);

impl Listener for Shipping {
    const SEGMENTS: bool = true;

    async fn segment(&mut self, segment: Written) -> Result<(), Interrupt> {
        std::fs::remove_file(&segment.path)?;
        self.0.push(segment);
        Ok(())
    }
}

/// Runs ffmpeg itself, to make a source.
fn make(arguments: &[&str], output: &Path) {
    let done = Command::new("ffmpeg").args(["-y", "-loglevel", "error"]).args(arguments).arg(output).status().unwrap();
    assert!(done.success());
}

async fn open(source: &Path) -> Media {
    FFprobe::new().open(source.to_str().unwrap()).await.unwrap()
}

const PICTURE: [&str; 4] = ["-f", "lavfi", "-i", "testsrc2=size=320x180:rate=10:duration=3"];
const SOUND: [&str; 4] = ["-f", "lavfi", "-i", "sine=duration=3"];

struct Bench(tempfile::TempDir);

impl Bench {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// Ten seconds of picture, two dubs, a subtitle track and a title.
    async fn film(&self) -> Media {
        let subtitles = self.path("film.srt");
        std::fs::write(&subtitles, "1\n00:00:01,000 --> 00:00:02,500\nHello\n").unwrap();
        let film = self.path("film.mkv");
        let done = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=25:duration=10"])
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=9.8", "-i"])
            .arg(&subtitles)
            .args(["-map", "0:v", "-map", "1:a", "-map", "1:a", "-map", "2:s", "-c:v", "libx264", "-preset"])
            .args(["ultrafast", "-pix_fmt", "yuv420p", "-g", "50", "-c:a", "aac", "-c:s", "srt"])
            .args(["-metadata", "title=A film", "-metadata:s:a:0", "language=eng", "-metadata:s:a:1", "language=fra"])
            .arg(&film)
            .status()
            .unwrap();
        assert!(done.success());
        FFprobe::new().open(film.to_str().unwrap()).await.unwrap()
    }

    async fn pack(&self, output: impl Into<Output>) -> (utopia_video::Package, Vec<Written>) {
        let ladder = Ladder::new(Format::x264().params(["-sn", "-preset", "ultrafast"]), output)
            .rung(Representation::new(160, 90, 100).unwrap())
            .rung(Representation::new(320, 180, 300).unwrap());
        let mut shipping = Shipping::default();
        let film = self.film().await;
        let package = FFmpeg::new().threads(2).pack(&film, &ladder, &self.path("out"), &mut shipping).await.unwrap();

        // Everything was shipped, and the package describes exactly that.
        let mut shipped: Vec<_> = shipping.0.iter().map(|written| (written.file.clone(), written.size)).collect();
        let mut described: Vec<_> = package.segments().map(|segment| (segment.file.clone(), segment.size)).collect();
        shipped.sort();
        described.sort();
        assert_eq!(shipped, described);

        // Two rungs and two dubs, each of them as long as its source.
        let mediums: Vec<Medium> = package.variants.iter().map(|variant| variant.medium).collect();
        assert_eq!(mediums.iter().filter(|&&medium| medium == Medium::Video).count(), 2);
        let languages: Vec<&str> = package.variants.iter().filter_map(|variant| variant.language.as_deref()).collect();
        assert_eq!(languages, ["eng", "fra"]);
        for variant in &package.variants {
            let length: f64 = variant.segments.iter().map(|segment| segment.duration).sum();
            assert!((length - 10.0).abs() < 0.3, "{} lasts {length}", variant.id);
        }
        (package, shipping.0)
    }
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_source_is_described() {
    let film = Bench::new().film().await;
    let info = film.info();
    let video = info.video.as_ref().unwrap();
    assert_eq!((video.width, video.height, video.fps), (320, 180, Some(25.0)));
    assert_eq!((video.codec.as_deref(), video.ratio().as_deref()), (Some("h264"), Some("16:9")));
    assert_eq!(info.audio.as_ref().unwrap().codec.as_deref(), Some("aac"));
    assert!((info.duration.unwrap() - 10.0).abs() < 0.1);
    assert_eq!(info.tags["title"], "A film");
    let kinds: Vec<&Kind> = info.tracks.iter().map(|track| &track.kind).collect();
    assert_eq!(kinds, [&Kind::Video, &Kind::Audio, &Kind::Audio, &Kind::Subtitle]);
    assert!(info.playable());
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn an_hls_ladder_is_packed_and_shipped() {
    let bench = Bench::new();
    let (package, _) = bench.pack(Hls::new().segment(Duration::from_secs(4)).manifests(false)).await;
    assert_eq!(package.metadata, Metadata::Hls { target: 4.0, version: 6 });
    assert_eq!(package.variants[0].segments.len(), 3);
    assert!(package.manifests.is_empty());
    assert_eq!(std::fs::read_dir(bench.path("out")).unwrap().count(), 0);
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_dash_ladder_is_packed_and_shipped() {
    let bench = Bench::new();
    let (package, _) = bench.pack(Dash::new().segment(Duration::from_secs(4)).manifests(false)).await;
    let Metadata::Dash { kind, duration, .. } = &package.metadata else { panic!("dash") };
    assert_eq!((kind.as_deref(), duration.as_deref()), (Some("static"), Some("PT10.0S")));
    // Each segment has a length of its own, the shorter last one included.
    let lengths: Vec<_> = package.variants[0].segments.iter().map(|segment| segment.duration.round()).collect();
    assert_eq!(lengths, [0.0, 4.0, 4.0, 2.0]);
    assert!(package.variants[0].segments[0].init);
    assert_eq!(std::fs::read_dir(bench.path("out")).unwrap().count(), 0);
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_cmaf_ladder_names_its_dubs_in_the_master_too() {
    let bench = Bench::new();
    let (package, _) = bench.pack(Dash::cmaf().segment(Duration::from_secs(4))).await;
    let entries: Vec<&Path> =
        package.manifests.iter().filter(|manifest| manifest.entry).map(|manifest| manifest.path.as_path()).collect();
    assert_eq!(entries, [bench.path("out/manifest.mpd"), bench.path("out/master.m3u8")]);
    assert_eq!(package.manifests.len(), 6);
    let master = std::fs::read_to_string(bench.path("out/master.m3u8")).unwrap();
    assert!(master.contains("LANGUAGE=\"eng\"") && master.contains("LANGUAGE=\"fra\""), "{master}");
    assert!(master.starts_with("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n"), "{master}");
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn files_stills_sheets_and_subtitles_are_pulled_out() {
    let bench = Bench::new();
    let film = bench.film().await;
    let ffmpeg = FFmpeg::new();
    let anything = FFprobe::new().access(Access::unrestricted());

    let file = bench.path("small/film.mp4");
    let size = Representation::new(160, 160, 100).unwrap();
    let format = Format::x264().params(["-sn", "-preset", "ultrafast"]);
    ffmpeg.encode(&film, &format, Some(&size), &file, &mut ()).await.unwrap();
    let small = FFprobe::new().read(file.to_str().unwrap()).await.unwrap();
    let video = small.video.as_ref().unwrap();
    assert_eq!((video.width, video.height, small.sounds().count()), (160, 160, 2));

    let still = bench.path("still.jpg");
    ffmpeg.grab(&film, &Thumb::new().time(Duration::from_secs(3)), &still).await.unwrap();
    assert_eq!(anything.read(still.to_str().unwrap()).await.unwrap().video.unwrap().width, 320);

    let captions = bench.path("captions.vtt");
    ffmpeg.subtitles(&film, &[(3, &captions)]).await.unwrap();
    let captions = std::fs::read_to_string(captions).unwrap();
    assert!(captions.starts_with("WEBVTT") && captions.contains("Hello"), "{captions}");

    // A longer run's sheets do not survive a shorter one.
    let sheets = bench.path("sheets");
    let tile = Tile::new().grid(2, 2).unwrap();
    assert_eq!(
        ffmpeg
            .tile(&film, &tile.clone().interval(Duration::from_secs(1)).unwrap(), &sheets, &mut ())
            .await
            .unwrap()
            .images
            .len(),
        3
    );
    let sheet = ffmpeg.tile(&film, &tile, &sheets, &mut ()).await.unwrap();
    assert_eq!((sheet.images.len(), sheet.cues.len(), sheet.width, sheet.height), (2, 5, 160, 90));
    let last = &sheet.cues[4];
    assert_eq!((last.file.as_str(), last.x, last.y, last.start), ("sprite2.jpg", 0, 0, 8.0));
    assert!(!sheets.join("sprite3.jpg").exists());
    assert!(std::fs::read_to_string(sheet.vtt.unwrap()).unwrap().contains("sprite1.jpg#xywh=160,90,160,90"));
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_source_opened_for_plain_containers_cannot_be_a_playlist() {
    let bench = Bench::new();
    bench.film().await;
    let playlist = bench.path("list.mp4");
    std::fs::write(&playlist, "ffconcat version 1.0\nfile film.mkv\n").unwrap();
    let probe = FFprobe::new();
    let refused = probe.read(playlist.to_str().unwrap()).await;
    assert!(matches!(refused, Err(Error::Runtime(_))), "{refused:?}");
    assert!(probe.clone().access(Access::unrestricted()).read(playlist.to_str().unwrap()).await.is_ok());
    assert!(probe.read(bench.path("film.mkv").to_str().unwrap()).await.unwrap().playable());
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_url_that_cannot_be_opened_keeps_its_signature_to_itself() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    drop(server);
    let signature = "secret".repeat(300);
    let probe = FFprobe::new().read(&format!("http://127.0.0.1:{port}/a.mp4?signature={signature}")).await;
    let Err(Error::Runtime(failure)) = probe else { panic!("a failure") };
    assert!(failure.output.contains("/a.mp4"), "{}", failure.output);
    assert!(!failure.output.contains("secret"), "{}", failure.output);
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_source_cannot_write_into_the_manifest() {
    let bench = Bench::new();
    let source = bench.path("source.mkv");
    let forged = "en\"><Representation id=\"9\"><SegmentTemplate media=\"manifest.mpd\"><SegmentTimeline><S d=\"1\" \
        r=\"9223372036854775806\"/></SegmentTimeline></SegmentTemplate></Representation></AdaptationSet><AdaptationSet id=\"5";
    let forged = [format!("language={forged}"), format!("role={forged}")];
    let tags = ["-metadata:s:a:0", &forged[0], "-metadata:s:v:0", &forged[1], "-metadata", "location=+51.5-0.1/"];
    make(&[&PICTURE[..], &SOUND, &["-c:v", "libx264"], &tags].concat(), &source);
    let media = open(&source).await;
    assert!(
        media.info().sounds().any(|track| track.language.as_deref().is_some_and(|tag| tag.contains("SegmentTimeline")))
    );

    let ladder = Ladder::new(Format::x264(), Dash::cmaf().segment(Duration::from_secs(1)))
        .rung(Representation::new(160, 90, 100).unwrap());
    let package = FFmpeg::new().pack(&media, &ladder, &bench.path("out"), &mut ()).await.unwrap();
    assert_eq!(package.variants.len(), 2);
    assert!(package.segments().count() < 12);
    assert!(!std::fs::read_to_string(bench.path("out/manifest.mpd")).unwrap().contains("9223372036854775806"));

    let file = bench.path("file.mp4");
    FFmpeg::new().encode(&media, &Format::x264(), None, &file, &mut ()).await.unwrap();
    assert!(!open(&file).await.info().tags.contains_key("location"));
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_false_length_cannot_fill_the_disk() {
    let bench = Bench::new();
    let source = bench.path("source.mkv");
    make(&[&PICTURE[..], &["-c:v", "libx264"]].concat(), &source);
    let mut bytes = std::fs::read(&source).unwrap();
    // The Duration element: its id, a length of eight bytes and a float in milliseconds.
    let at = bytes.windows(3).position(|window| window == [0x44, 0x89, 0x88]).unwrap() + 3;
    bytes[at..at + 8].copy_from_slice(&6e9_f64.to_be_bytes());
    std::fs::write(&source, bytes).unwrap();

    let media = open(&source).await;
    assert_eq!(media.info().duration, Some(6_000_000.0));
    let tile = Tile::new().interval(Duration::from_secs(1)).and_then(|tile| tile.limit(50)).unwrap();
    let sheets = FFmpeg::new().tile(&media, &tile, &bench.path("out"), &mut ()).await.unwrap();
    assert_eq!((sheets.cues.len(), sheets.images.len()), (50, 2));
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn pictures_keep_the_shape_they_are_shown_in() {
    let bench = Bench::new();
    let (plain, turned, wide) = (bench.path("plain.mp4"), bench.path("turned.mp4"), bench.path("wide.mp4"));
    make(&[&PICTURE[..], &["-c:v", "libx264"]].concat(), &plain);
    make(&["-display_rotation", "90", "-i", plain.to_str().unwrap(), "-c", "copy"], &turned);
    make(&[&PICTURE[..], &["-c:v", "libx264", "-aspect", "4:3"]].concat(), &wide);

    let ffmpeg = FFmpeg::new();
    for (source, height) in [(&plain, 90), (&turned, 284), (&wide, 120)] {
        let sheets = ffmpeg.tile(&open(source).await, &Tile::new(), &bench.path("out"), &mut ()).await.unwrap();
        assert_eq!((sheets.width, sheets.height), (160, height), "{}", source.display());
    }
    let still = bench.path("still.jpg");
    ffmpeg.grab(&open(&wide).await, &Thumb::new(), &still).await.unwrap();
    let still = FFprobe::new().access(Access::unrestricted()).read(still.to_str().unwrap()).await.unwrap();
    assert_eq!(still.video.unwrap().height, 240);
    // A percent sign is part of the name.
    ffmpeg.grab(&open(&wide).await, &Thumb::new(), &bench.path("50% still%d.jpg")).await.unwrap();
    assert!(bench.path("50% still%d.jpg").is_file());
    let sheets = ffmpeg.tile(&open(&wide).await, &Tile::new(), &bench.path("50% off"), &mut ()).await.unwrap();
    assert!(sheets.images[0].is_file());
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn cover_art_is_not_taken_for_the_film() {
    let bench = Bench::new();
    let (plain, cover, film) = (bench.path("plain.mp4"), bench.path("cover.png"), bench.path("film.mp4"));
    make(&[&PICTURE[..], &["-c:v", "libx264"]].concat(), &plain);
    make(&["-f", "lavfi", "-i", "color=red:size=200x200", "-frames:v", "1"], &cover);
    let inputs = ["-i", cover.to_str().unwrap(), "-i", plain.to_str().unwrap()];
    make(&[&inputs[..], &["-map", "0", "-map", "1", "-c", "copy", "-disposition:v:0", "attached_pic"]].concat(), &film);

    let media = open(&film).await;
    let still = bench.path("still.jpg");
    let ffmpeg = FFmpeg::new();
    ffmpeg.grab(&media, &Thumb::new().time(Duration::from_secs(1)), &still).await.unwrap();
    let probe = FFprobe::new().access(Access::unrestricted());
    assert_eq!(probe.read(still.to_str().unwrap()).await.unwrap().video.unwrap().height, 180);
    // Nothing is there to be found past the end, and the old still is not it. ffmpeg 8 fails
    // where ffmpeg 6 writes nothing.
    ffmpeg.grab(&media, &Thumb::new().time(Duration::from_secs(60)), &still).await.unwrap_err();

    let ladder = Ladder::new(Format::x264(), Hls::new().fragmented(true).name("initial").unwrap())
        .rung(Representation::new(160, 90, 100).unwrap());
    let package = ffmpeg.pack(&media, &ladder, &bench.path("out"), &mut Shipping::default()).await.unwrap();
    assert_eq!(package.variants[0].segments[0].file, "initial_90p_init.mp4");
    ffmpeg.encode(&media, &Format::x264(), None, &bench.path("file.mp4"), &mut ()).await.unwrap();
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn tracks_of_different_lengths_are_described_as_they_are() {
    let bench = Bench::new();
    let source = bench.path("source.mkv");
    make(&[&PICTURE[..], &["-f", "lavfi", "-i", "sine=duration=1", "-c:v", "libx264"]].concat(), &source);
    let media = open(&source).await;
    for addressing in [Addressing::Timeline, Addressing::Number, Addressing::List] {
        let output =
            Dash::new().addressing(addressing).segment(Duration::from_secs(1)).init("i_$RepresentationID$.mp4");
        let ladder = Ladder::new(Format::x264(), output.unwrap())
            .rung(Representation::new(160, 90, 100).unwrap())
            .rung(Representation::new(320, 180, 300).unwrap());
        let mut shipping = Shipping::default();
        let package = FFmpeg::new().pack(&media, &ladder, &bench.path("out"), &mut shipping).await.unwrap();
        assert_eq!(shipping.0.len(), package.segments().count(), "{addressing:?}");
        // Initialisation segments are written last, so one taken early is empty.
        assert!(shipping.0.iter().all(|written| written.size > 0), "{addressing:?}: {:?}", shipping.0);
        let length: f64 = package.variants[0].segments.iter().map(|segment| segment.duration).sum();
        assert!((length - 3.0).abs() < 0.1, "{addressing:?}: {length}");
    }
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn the_segments_of_a_longer_package_are_not_taken_for_new_ones() {
    let bench = Bench::new();
    let (long, short) = (bench.path("long.mkv"), bench.path("short.mkv"));
    make(&[&PICTURE[..], &["-c:v", "libx264"]].concat(), &long);
    make(&[&PICTURE[..], &["-t", "1", "-c:v", "libx264"]].concat(), &short);
    for (source, count) in [(long, 3), (short, 1)] {
        let output = Dash::new().addressing(Addressing::Number).segment(Duration::from_secs(1));
        let ladder = Ladder::new(Format::x264(), output).rung(Representation::new(160, 90, 100).unwrap());
        let package = FFmpeg::new().pack(&open(&source).await, &ladder, &bench.path("out"), &mut ()).await.unwrap();
        assert_eq!(package.segments().filter(|segment| !segment.init).count(), count);
    }
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn sound_alone_is_one_variant_a_track() {
    let bench = Bench::new();
    let source = bench.path("source.m4a");
    make(&SOUND, &source);
    let output = Hls::new().segment(Duration::from_secs(1)).url("https://cdn.example.com/get?f=v-").unwrap();
    let ladder = Ladder::new(Format::x264().audio_bitrate(64), output).rung(Representation::sound());
    let package = FFmpeg::new().pack(&open(&source).await, &ladder, &bench.path("out"), &mut ()).await.unwrap();
    let [variant] = &package.variants[..] else { panic!("one variant") };
    assert_eq!(variant.medium, Medium::Audio);
    assert!(variant.bandwidth.is_some());
}

//! Whole jobs on the real ffmpeg.

use std::path::{Path, PathBuf};
use std::process::Command;

use utopia_video::{
    Access, Dash, Error, FFmpeg, FFprobe, Format, Hls, Interrupt, Kind, Ladder, Listener, Media, Medium, Metadata,
    Output, Representation, Result, Thumb, Tile, Written,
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
            .rung(Representation::new(160, 90, 100, 64).unwrap())
            .rung(Representation::new(320, 180, 300, 96).unwrap());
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
    assert!((info.duration - 10.0).abs() < 0.1);
    assert_eq!(info.tags["title"], "A film");
    let kinds: Vec<&Kind> = info.tracks.iter().map(|track| &track.kind).collect();
    assert_eq!(kinds, [&Kind::Video, &Kind::Audio, &Kind::Audio, &Kind::Subtitle]);
    assert!(info.playable());
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn an_hls_ladder_is_packed_and_shipped() {
    let bench = Bench::new();
    let (package, _) = bench.pack(Hls::new().segment(4.0).manifests(false)).await;
    assert_eq!(package.metadata, Metadata::Hls { target: 4.0, version: 6 });
    assert_eq!(package.variants[0].segments.len(), 3);
    assert!(package.manifests.is_empty());
    assert_eq!(std::fs::read_dir(bench.path("out")).unwrap().count(), 0);
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_dash_ladder_is_packed_and_shipped() {
    let bench = Bench::new();
    let (package, _) = bench.pack(Dash::new().segment(4.0).manifests(false)).await;
    let Metadata::Dash { kind, duration, .. } = &package.metadata else { panic!("dash") };
    assert_eq!((kind.as_str(), duration.as_str()), ("static", "PT10.0S"));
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
    let (package, _) = bench.pack(Dash::cmaf().template(true).timeline(true).segment(4.0)).await;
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

    let file = bench.path("small/film.mp4");
    let size = Representation::new(160, 160, 100, 64).unwrap();
    let format = Format::x264().params(["-sn", "-preset", "ultrafast"]);
    ffmpeg.encode(&film, &format, Some(&size), &file, &mut ()).await.unwrap();
    let small = FFprobe::new().read(file.to_str().unwrap()).await.unwrap();
    let video = small.video.unwrap();
    assert_eq!((video.width, video.height, small.audio_tracks.len()), (160, 160, 2));

    let still = bench.path("still.jpg");
    ffmpeg.grab(&film, &Thumb::new().time(3.0).unwrap(), &still).await.unwrap();
    assert_eq!(FFprobe::new().read(still.to_str().unwrap()).await.unwrap().video.unwrap().width, 320);

    let captions = bench.path("captions.vtt");
    ffmpeg.subtitle(&film, 3, &captions, None).await.unwrap();
    let captions = std::fs::read_to_string(captions).unwrap();
    assert!(captions.starts_with("WEBVTT") && captions.contains("Hello"), "{captions}");

    // A longer run's sheets do not survive a shorter one.
    let sheets = bench.path("sheets");
    let tile = Tile::new().grid(2, 2).unwrap();
    assert_eq!(ffmpeg.tile(&film, &tile.clone().interval(1.0).unwrap(), &sheets).await.unwrap().images.len(), 3);
    let sheet = ffmpeg.tile(&film, &tile, &sheets).await.unwrap();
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
    let playlist = bench.path("list.m3u8");
    std::fs::write(&playlist, "#EXTM3U\n#EXTINF:10,\nfilm.mkv\n").unwrap();
    let access = Access::new().formats(["mov", "matroska"]).unwrap();
    let probe = FFprobe::new().access(access);
    let refused = probe.read(playlist.to_str().unwrap()).await;
    assert!(matches!(refused, Err(Error::Runtime(_))), "{refused:?}");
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

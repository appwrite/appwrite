//! Encrypted packages: what ffmpeg and Shaka Packager are asked for, and what is
//! made of the packager's answer.
//!
//! Stand-ins run for both, except in the tests that are ignored where the real ones
//! are not installed. `fixtures/commands.json` holds what the stand-ins are handed,
//! with the directory they run in written as `{dir}`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;
use utopia_video::{
    Access, Addressing, Cause, Dash, Error, FFmpeg, FFprobe, Format, Hls, Interrupt, Key, Ladder, Listener, Media,
    Medium, Output, Package, Progress, Protection, Representation, Result, Scheme, Shaka, System, Written,
};

const KID: &str = "0123456789abcdef0123456789abcdef";
const KEY: &str = "00112233445566778899aabbccddeeff";
const IV: &str = "0f0e0d0c0b0a09080706050403020100";

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn protection(scheme: Scheme) -> Protection {
    let iv = (scheme == Scheme::Cbcs).then_some(IV);
    Protection::new(scheme, Key::new(KID, KEY, iv).unwrap()).unwrap()
}

fn rung(width: u32, height: u32, video: u32) -> Representation {
    Representation::new(width, height, video).unwrap()
}

/// Hears everything, and takes every segment away as an uploader would.
#[derive(Default)]
struct Hearing {
    percents: Vec<f64>,
    shipped: Vec<String>,
    logged: Vec<String>,
}

impl Listener for Hearing {
    const SEGMENTS: bool = true;

    async fn progress(&mut self, progress: Progress) -> Result<(), Interrupt> {
        if self.percents.last() != Some(&progress.percent) {
            self.percents.push(progress.percent);
        }
        Ok(())
    }

    async fn segment(&mut self, segment: Written) -> Result<(), Interrupt> {
        std::fs::remove_file(&segment.path)?;
        self.shipped.push(segment.file);
        Ok(())
    }

    fn log(&mut self, line: &str) {
        self.logged.push(line.to_owned());
    }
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

    /// A source ffprobe describes as `info`.
    async fn media(&self, info: &str) -> Media {
        let source = self.dir.path().join("source.mp4");
        std::fs::write(&source, "").unwrap();
        std::fs::write(source.with_extension("mp4.json"), self.fixtures["infos"][info].to_string()).unwrap();
        let probe = FFprobe::new().binary(fixture("ffprobe")).access(Access::unrestricted());
        probe.open(source.to_str().unwrap()).await.unwrap()
    }

    /// What the packager's stand-in does once it has noted what it was handed.
    fn script(&self, script: &str) {
        std::fs::write(self.out("script"), script).unwrap();
    }

    async fn pack(&self, media: &Media, ladder: &Ladder, scheme: Scheme, listener: &mut Hearing) -> Result<Package> {
        let (ffmpeg, shaka) = (FFmpeg::new().binary(fixture("stage")), Shaka::new().binary(fixture("packager")));
        shaka.pack(&ffmpeg.threads(2), media, ladder, &protection(scheme), &self.out(""), listener).await
    }

    /// What a stand-in noted in `file`: its arguments, apart.
    fn handed(&self, file: &str) -> Vec<String> {
        let handed = std::fs::read_to_string(self.out(file)).unwrap();
        handed.split_terminator('\0').map(str::to_owned).collect()
    }

    fn expected(&self, job: &str) -> Vec<String> {
        let dir = self.dir.path().to_str().unwrap();
        let expected = self.fixtures["commands"][job].as_array().unwrap_or_else(|| panic!("no fixture \"{job}\""));
        expected.iter().map(|argument| argument.as_str().unwrap().replace("{dir}", dir)).collect()
    }

    /// Nothing of the handover outlives the job.
    fn assert_nothing_staged(&self) {
        assert!(!self.out(".staging").exists(), "the staging directory is removed");
    }
}

/// A manifest as Shaka Packager writes it for two rungs and three dubs: the sets not in
/// the order they were asked for, and the languages in two letters.
fn manifest(scheme: &str, kid: &str) -> String {
    let protected = |scheme: &str| {
        format!(
            r#"<ContentProtection value="{scheme}" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="{kid}"/>
            <ContentProtection schemeIdUri="urn:uuid:1077efec-c0b2-4d02-ace3-3c1e52e2fb4b"><cenc:pssh>Q0xFQVI=</cenc:pssh></ContentProtection>
            <ContentProtection value="MSPR 2.0" schemeIdUri="urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95"><cenc:pssh>UExBWQ==</cenc:pssh><mspr:pro>SEVBREVS</mspr:pro></ContentProtection>
            <ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><cenc:pssh>V0lERQ==</cenc:pssh></ContentProtection>"#
        )
    };
    let protected = if scheme.is_empty() { String::new() } else { protected(scheme) };
    let track = |id: u32, attributes: &str| {
        format!(
            r#"<Representation id="{id}" bandwidth="1000" {attributes}>
              <SegmentTemplate timescale="1000" initialization="stream_init_{id}.m4s" media="stream_chunk_{id}_$Number%05d$.m4s" startNumber="1">
                <SegmentTimeline><S t="0" d="4000" r="2"/></SegmentTimeline></SegmentTemplate></Representation>"#
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
        <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" xmlns:cenc="urn:mpeg:cenc:2013" xmlns:mspr="urn:microsoft:playready" profiles="urn:mpeg:dash:profile:isoff-live:2011" minBufferTime="PT2S" type="static" mediaPresentationDuration="PT12S">
          <Period id="0">
            <AdaptationSet id="1" contentType="audio" lang="fr">{protected}{french}</AdaptationSet>
            <AdaptationSet id="2" contentType="video">{protected}{high}{low}</AdaptationSet>
            <AdaptationSet id="0" contentType="audio" lang="en">{protected}{english}</AdaptationSet>
            <AdaptationSet id="3" contentType="audio" lang="und">{protected}{unnamed}</AdaptationSet>
          </Period>
        </MPD>"#,
        french = track(3, r#"codecs="mp4a.40.2" mimeType="audio/mp4""#),
        high = track(1, r#"codecs="avc1.64001f" mimeType="video/mp4" width="1280" height="720""#),
        low = track(0, r#"codecs="avc1.64001e" mimeType="video/mp4" width="640" height="360""#),
        english = track(2, r#"codecs="mp4a.40.2" mimeType="audio/mp4""#),
        unnamed = track(4, r#"codecs="mp4a.40.2" mimeType="audio/mp4""#),
    )
}

/// Has the stand-in write `manifest` and the three segments it names for each stream,
/// the last of them after a while.
fn packaging(manifest: &str) -> String {
    let named = |name: &str| (0..5).map(|stream| name.replace("{}", &stream.to_string())).collect::<Vec<_>>().join(" ");
    let first = ["stream_init_{}.m4s", "stream_chunk_{}_00001.m4s", "stream_chunk_{}_00002.m4s"].map(named).join(" ");
    format!(
        "cd \"$dir\"\nfor file in {first}; do printf segment > $file; done\nsleep 0.8\n\
         for file in {}; do printf segment > $file; done\ncat > manifest.mpd <<'MPD'\n{manifest}\nMPD\n",
        named("stream_chunk_{}_00003.m4s"),
    )
}

fn two_dubs() -> Ladder {
    let format =
        Format::x264().crf(18).audio_bitrate(128).keyframe(Duration::from_secs(2)).params(["-preset", "faster"]);
    Ladder::new(format, Dash::new().segment(Duration::from_secs(4)).manifests(false))
        .rung(rung(640, 360, 800))
        .rung(rung(1280, 720, 2538))
}

#[utopia_async::test]
async fn each_rung_is_encoded_to_a_file_and_the_packager_is_handed_them_with_the_key_apart() {
    let bench = Bench::new();
    let film = bench.media("film").await;

    // The stand-in for the packager writes nothing, so the job fails once it has run.
    let failed = bench.pack(&film, &two_dubs(), Scheme::Cenc, &mut Hearing::default()).await;
    assert!(matches!(failed, Err(Error::Runtime(_))), "{failed:?}");
    assert_eq!(bench.handed(".encode-0.mp4"), bench.expected("protected dash: first rung"));
    assert_eq!(bench.handed(".encode-1.mp4"), bench.expected("protected dash: second rung"));
    assert_eq!(bench.handed(".arguments"), bench.expected("protected dash: packager"));
    let flags = std::fs::read_to_string(bench.out(".flags")).unwrap();
    assert_eq!(flags, format!("--enable_raw_key_encryption\n--keys=label=:key_id={KID}:key={KEY}\n"));
    // Only the user the job runs as could read the key, in a directory only it could open.
    assert_eq!(std::fs::read_to_string(bench.out(".modes")).unwrap(), "-rw-------\ndrwx------\n");
    assert!(!bench.handed(".arguments").iter().any(|argument| argument.contains(KEY)));
    bench.assert_nothing_staged();

    // CMAF: the same segments behind an HLS playlist tree, where each dub is named.
    let output = Dash::cmaf().master("main.m3u8").and_then(|output| output.name("film")).unwrap();
    let cmaf = |rung| Ladder::new(Format::x264().audio_bitrate(64), output.clone()).rung(rung);
    let failed = bench.pack(&film, &cmaf(rung(640, 360, 800)), Scheme::Cbcs, &mut Hearing::default()).await;
    assert!(matches!(failed, Err(Error::Runtime(_))), "{failed:?}");
    assert_eq!(bench.handed(".arguments"), bench.expected("protected cmaf: packager"));
    let flags = std::fs::read_to_string(bench.out(".flags")).unwrap();
    assert_eq!(flags, format!("--enable_raw_key_encryption\n--keys=label=:key_id={KID}:key={KEY}:iv={IV}\n"));

    let sound = bench.media("sound").await;
    let ladder = Ladder::new(Format::x264().audio_bitrate(64), output.params(["--io_block_size", "65536"]))
        .rung(Representation::sound());
    let failed = bench.pack(&sound, &ladder, Scheme::Cbcs, &mut Hearing::default()).await;
    assert!(matches!(failed, Err(Error::Runtime(_))), "{failed:?}");
    assert_eq!(bench.handed(".encode-0.mp4"), bench.expected("protected cmaf: sound"));
    assert_eq!(bench.handed(".arguments"), bench.expected("protected cmaf: sound packager"));
}

#[utopia_async::test]
async fn a_package_is_described_in_the_order_and_the_languages_it_was_asked_for() {
    let bench = Bench::new();
    bench.script(&packaging(&manifest("cenc", "01234567-89ab-cdef-0123-456789abcdef")));
    let mut hearing = Hearing::default();
    let package = bench.pack(&bench.media("film").await, &two_dubs(), Scheme::Cenc, &mut hearing).await.unwrap();

    let described: Vec<_> = package
        .variants
        .iter()
        .map(|variant| (variant.id.as_str(), variant.medium, variant.height, variant.language.as_deref()))
        .collect();
    assert_eq!(
        described,
        [
            ("0", Medium::Video, Some(360), None),
            ("1", Medium::Video, Some(720), None),
            ("2", Medium::Audio, None, Some("eng")),
            ("3", Medium::Audio, None, Some("fra")),
            // The source names a language for it that cannot be written down.
            ("4", Medium::Audio, None, None),
        ]
    );
    assert!(package.variants.iter().all(|variant| variant.kid.as_deref() == Some(KID)));
    assert!(package.encrypted(KID) && package.encrypted(&KID.to_uppercase()));
    assert!(!package.encrypted("ffffffffffffffffffffffffffffffff"));

    let protection = package.protection.as_ref().unwrap();
    assert_eq!(protection.scheme, Scheme::Cenc);
    let told = |system| protection.system(system).map(|pssh| (pssh.data.as_str(), pssh.header.as_deref()));
    assert_eq!(told(System::Widevine), Some(("V0lERQ==", None)));
    assert_eq!(told(System::PlayReady), Some(("UExBWQ==", Some("SEVBREVS"))));
    assert_eq!(told(System::ClearKey), Some(("Q0xFQVI=", None)));
    assert_eq!(told(System::FairPlay), None);

    // A segment is handed over once the next one of its stream is there, so the first of
    // each went while the packager still ran. The rest, and what starts each stream,
    // went when it was done.
    let (during, after) = hearing.shipped.split_at(5);
    assert_eq!(during, (0..5).map(|stream| format!("stream_chunk_{stream}_00001.m4s")).collect::<Vec<_>>());
    assert_eq!(after.len(), 15, "{after:?}");
    assert_eq!(package.segments().count(), 20);
    assert!(package.segments().all(|segment| segment.size == 7));
    assert!(package.manifests.is_empty() && !bench.out("manifest.mpd").exists());

    // Two rungs share the encoding, which is nine tenths of the job.
    let percents = &hearing.percents;
    assert!(percents.windows(2).all(|pair| pair[0] < pair[1]), "{percents:?}");
    assert!(percents.contains(&45.0) && percents.contains(&90.0), "{percents:?}");
    assert!(percents.iter().any(|percent| *percent > 90.0 && *percent < 100.0), "{percents:?}");
    assert_eq!(percents.last(), Some(&100.0));
    bench.assert_nothing_staged();
}

#[utopia_async::test]
async fn a_package_that_is_not_encrypted_with_the_key_is_no_package() {
    let refused = "The packager wrote a package that is not encrypted with the key it was given";
    for (case, manifest) in [
        ("another key", manifest("cenc", "ffffffff-89ab-cdef-0123-456789abcdef")),
        ("another scheme", manifest("cbcs", "01234567-89ab-cdef-0123-456789abcdef")),
        ("not encrypted", manifest("", "")),
    ] {
        let bench = Bench::new();
        bench.script(&packaging(&manifest));
        let packed = bench.pack(&bench.media("film").await, &two_dubs(), Scheme::Cenc, &mut Hearing::default()).await;
        let Err(Error::Runtime(failure)) = packed else { panic!("{case}: {packed:?}") };
        assert_eq!((failure.cause, failure.message.as_str()), (Cause::Output, refused), "{case}");
        bench.assert_nothing_staged();
    }
}

#[utopia_async::test]
async fn a_packager_that_fails_does_not_get_its_key_reported() {
    let bench = Bench::new();
    // As Shaka Packager turns down a key: by repeating it.
    bench.script(&format!(
        "echo 'packager_main.cc:263] Empty key or invalid hex string for key: {KEY}' >&2\n\
         echo \"Failed to parse $(tail -n 1 \"$flags\")\" >&2\nexit 1"
    ));
    let mut hearing = Hearing::default();
    let packed = bench.pack(&bench.media("film").await, &two_dubs(), Scheme::Cenc, &mut hearing).await;
    let Err(Error::Runtime(failure)) = packed else { panic!("{packed:?}") };

    assert_eq!(failure.cause, Cause::Exit(1));
    assert_eq!(
        failure.output,
        format!(
            "packager_main.cc:263] Empty key or invalid hex string for key: ***\n\
             Failed to parse --keys=label=:key_id={KID}:key=***"
        )
    );
    assert_eq!(hearing.logged.len(), 2);
    let reported = format!("{failure:?} {:?}", hearing.logged);
    assert!(!reported.contains(KEY), "{reported}");
    bench.assert_nothing_staged();
}

#[utopia_async::test]
async fn a_job_that_cannot_be_encrypted_never_reaches_ffmpeg() {
    let bench = Bench::new();
    let film = bench.media("film").await;
    let pack = async |media: &Media, ladder: Ladder, dir: &str| {
        let (ffmpeg, shaka) = (FFmpeg::new().binary(fixture("stage")), Shaka::new().binary(fixture("packager")));
        let packed = shaka.pack(&ffmpeg, media, &ladder, &protection(Scheme::Cenc), &bench.out(dir), &mut ()).await;
        let error = packed.unwrap_err();
        assert!(matches!(error, Error::Input(_) | Error::Unsupported(_)), "{error:?}");
        error.to_string()
    };
    let ladder = |output: Output| Ladder::new(Format::x264(), output).rung(rung(640, 360, 800));
    let dash = |output: Result<Dash>| ladder(output.unwrap().into());

    let hls = ladder(Hls::new().fragmented(true).into());
    assert!(pack(&film, hls, "").await.starts_with("HLS alone cannot be encrypted"));
    let empty = Ladder::new(Format::x264(), Dash::new());
    assert_eq!(pack(&film, empty, "").await, "At least one representation is required");
    assert_eq!(
        pack(&film, dash(Ok(Dash::new().addressing(Addressing::List))), "").await,
        "An encrypted package records the length of every segment"
    );
    assert!(pack(&film, dash(Dash::new().init("i_$Number$.m4s")), "").await.contains("$RepresentationID$"));
    assert!(pack(&film, dash(Dash::new().media("s_$RepresentationID$.m4s")), "").await.contains("$Number$"));
    assert!(pack(&film, dash(Ok(Dash::new())), "a,b").await.ends_with("it has a comma"));
    let silent = bench.media("silent").await;
    let sound = Ladder::new(Format::x264(), Dash::new()).rung(Representation::sound());
    assert!(pack(&silent, sound, "").await.contains("nothing that the ladder asks for"));

    let touched: Vec<_> = std::fs::read_dir(bench.out("")).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert!(touched.is_empty(), "{touched:?}");
}

/// ffmpeg itself, saying nothing but what goes wrong.
fn ffmpeg() -> Command {
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(["-y", "-hide_banner", "-loglevel", "error"]);
    ffmpeg
}

/// Ten seconds of picture and two dubs.
async fn film(dir: &Path) -> Media {
    let film = dir.join("film.mkv");
    let made = ffmpeg()
        .args(["-f", "lavfi", "-i", "testsrc2=size=320x180:rate=25:duration=10"])
        .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=10", "-map", "0:v", "-map", "1:a", "-map", "1:a"])
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac"])
        .args(["-metadata:s:a:0", "language=fra", "-metadata:s:a:1", "language=eng"])
        .arg(&film)
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    FFprobe::new().open(film.to_str().unwrap()).await.unwrap()
}

/// Whether ffmpeg decodes the start of a stream without complaint, given `key`.
fn plays(dir: &Path, stream: &str, key: Option<&str>) -> bool {
    let whole = dir.join(format!("{stream}.mp4"));
    let parts = [format!("stream_init_{stream}.m4s"), format!("stream_chunk_{stream}_00001.m4s")];
    let bytes: Vec<u8> = parts.iter().flat_map(|part| std::fs::read(dir.join(part)).unwrap()).collect();
    std::fs::write(&whole, bytes).unwrap();
    let decoded = ffmpeg()
        .args(["-xerror", "-err_detect", "explode"])
        .args(key.map(|key| ["-decryption_key", key]).into_iter().flatten())
        .arg("-i")
        .arg(&whole)
        .args(["-f", "null", "-"])
        .output()
        .unwrap();
    decoded.status.success() && decoded.stderr.is_empty()
}

#[utopia_async::test]
#[ignore = "needs ffmpeg and Shaka Packager"]
async fn what_the_packager_writes_opens_with_the_key_and_with_nothing_else() {
    for (output, scheme) in [(Dash::new(), Scheme::Cenc), (Dash::cmaf(), Scheme::Cbcs)] {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let media = film(dir.path()).await;
        let format = Format::x264().keyframe(Duration::from_secs(2)).params(["-preset", "ultrafast", "-af", "anull"]);
        let ladder = Ladder::new(format, output.segment(Duration::from_secs(4)))
            .rung(rung(160, 90, 100))
            .rung(rung(320, 180, 300));
        let mut hearing = Recording::default();
        let package = Shaka::new()
            .pack(&FFmpeg::new().threads(2), &media, &ladder, &protection(scheme), &out, &mut hearing)
            .await
            .unwrap();

        let described: Vec<_> = package
            .variants
            .iter()
            .map(|variant| (variant.id.as_str(), variant.medium, variant.height, variant.language.as_deref()))
            .collect();
        assert_eq!(
            described,
            [
                ("0", Medium::Video, Some(90), None),
                ("1", Medium::Video, Some(180), None),
                ("2", Medium::Audio, None, Some("fra")),
                ("3", Medium::Audio, None, Some("eng")),
            ],
            "{scheme:?}"
        );
        for variant in &package.variants {
            let lengths: Vec<f64> =
                variant.segments.iter().filter(|segment| !segment.init).map(|s| s.duration).collect();
            assert_eq!(lengths.len(), 3, "{scheme:?} {}: cut at the keyframes ffmpeg was told to force", variant.id);
            assert!((lengths.iter().sum::<f64>() - 10.0).abs() < 0.3, "{scheme:?} {}: {lengths:?}", variant.id);
        }

        assert!(package.encrypted(KID), "{scheme:?}");
        let protection = package.protection.as_ref().unwrap();
        assert_eq!(protection.scheme, scheme);
        for system in [System::Widevine, System::PlayReady, System::ClearKey] {
            assert!(protection.system(system).is_some_and(|pssh| !pssh.data.is_empty()), "{scheme:?} {system:?}");
        }
        assert!(protection.system(System::PlayReady).unwrap().header.is_some());

        // Every file that was reported is one the package describes, and the other way around.
        let mut reported = hearing.written.clone();
        let mut described: Vec<String> = package.segments().map(|segment| segment.file.clone()).collect();
        reported.sort();
        described.sort();
        assert_eq!(reported, described, "{scheme:?}");
        assert_eq!(hearing.percents.last(), Some(&100.0));
        assert!(!out.join(".staging").exists());
        let kept = package.manifests.iter().filter(|manifest| manifest.entry).count();
        assert_eq!(kept, if scheme == Scheme::Cbcs { 2 } else { 1 }, "{scheme:?}");

        for stream in ["0", "1", "2", "3"] {
            assert!(plays(&out, stream, Some(KEY)), "{scheme:?} stream {stream} opens with its key");
            assert!(!plays(&out, stream, Some(KID)), "{scheme:?} stream {stream} does not open with another key");
            assert!(!plays(&out, stream, None), "{scheme:?} stream {stream} does not open without a key");
        }
    }
}

/// Hears everything and leaves the segments where they are.
#[derive(Default)]
struct Recording {
    percents: Vec<f64>,
    written: Vec<String>,
}

impl Listener for Recording {
    const SEGMENTS: bool = true;

    async fn progress(&mut self, progress: Progress) -> Result<(), Interrupt> {
        self.percents.push(progress.percent);
        Ok(())
    }

    async fn segment(&mut self, segment: Written) -> Result<(), Interrupt> {
        self.written.push(segment.file);
        Ok(())
    }
}

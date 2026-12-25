//! How a run is watched, reported and stopped, on a stand-in for ffmpeg that does
//! what each test tells it to.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use utopia_video::{
    Access, Cause, Error, FFmpeg, FFprobe, Format, Hls, Interrupt, Ladder, Listener, Media, Package, Progress,
    Representation, Result, Written,
};

const INFO: &str =
    r#"{"format":{"duration":"10"},"streams":[{"codec_type":"video","index":0,"width":640,"height":360}]}"#;

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[derive(Default)]
struct Recorder {
    progress: Vec<Progress>,
    segments: Vec<Written>,
    log: Vec<String>,
    /// Stop once progress reaches this many percent.
    stop: Option<f64>,
}

impl Listener for Recorder {
    const SEGMENTS: bool = true;

    async fn progress(&mut self, progress: Progress) -> Result<(), Interrupt> {
        self.progress.push(progress);
        match self.stop {
            Some(at) if progress.percent >= at => Err("enough".into()),
            _ => Ok(()),
        }
    }

    async fn segment(&mut self, segment: Written) -> Result<(), Interrupt> {
        std::fs::remove_file(&segment.path)?;
        self.segments.push(segment);
        Ok(())
    }

    fn log(&mut self, line: &str) {
        self.log.push(line.to_owned());
    }
}

struct Bench {
    dir: tempfile::TempDir,
    media: Media,
}

impl Bench {
    /// A job whose ffmpeg runs `script`.
    async fn new(script: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.mp4");
        std::fs::write(&source, "").unwrap();
        std::fs::write(dir.path().join("source.mp4.json"), INFO).unwrap();
        std::fs::create_dir(dir.path().join("out")).unwrap();
        std::fs::write(dir.path().join("out/script"), script).unwrap();
        let media = FFprobe::new().binary(fixture("ffprobe")).open(source.to_str().unwrap()).await.unwrap();
        Self { dir, media }
    }

    fn out(&self) -> PathBuf {
        self.dir.path().join("out")
    }

    async fn pack(&self, timeout: Option<u64>, listener: &mut impl Listener) -> Result<Package> {
        let ladder =
            Ladder::new(Format::x264(), Hls::new().manifests(false)).rung(Representation::new(640, 360, 800).unwrap());
        let ffmpeg = FFmpeg::new().binary(fixture("ffmpeg")).timeout(timeout.map(Duration::from_secs));
        ffmpeg.pack(&self.media, &ladder, &self.out(), listener).await
    }

    async fn failure(&self, timeout: Option<u64>) -> utopia_video::Failure {
        match self.pack(timeout, &mut Recorder::default()).await {
            Err(Error::Runtime(failure)) => failure,
            other => panic!("{other:?}"),
        }
    }
}

#[utopia_async::test]
async fn progress_and_segments_are_reported_while_the_run_goes_on() {
    let bench = Bench::new(
        r##"cd "$dir"
        printf 'frame=0\nout_time_us=N/A\nout_time_ms=-5\nprogress=continue\n'
        printf one > stream_360p_0.ts; printf three > stream_360p_1.ts; printf x > another_0.ts; printf x > another_1.ts
        printf 'frame=50\nfps=25.5\nspeed=1.25x\r\nout_time_us=5000000\nprogress=continue\n'
        while [ -f stream_360p_0.ts ]; do sleep 0.01; done
        echo 'a warning' >&2
        printf '#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8\n' > master.m3u8
        printf '#EXTM3U\n#EXTINF:6,\nstream_360p_0.ts\n#EXTINF:4,\nstream_360p_1.ts\n' > v.m3u8
        printf 'out_time_us=99000000\nout_time_ms=99000000\nprogress=end'"##,
    )
    .await;
    let mut recorder = Recorder::default();
    let package = bench.pack(Some(20), &mut recorder).await.unwrap();

    let half = Progress { percent: 50.0, time: 5.0, frame: 50, fps: 25.5, speed: 1.25 };
    assert_eq!(recorder.progress, [half, Progress { percent: 100.0, time: 10.0, ..half }]);
    assert_eq!(recorder.log, ["a warning"]);
    // The first left while ffmpeg waited for it to go, the second at the end.
    let shipped: Vec<_> = recorder.segments.iter().map(|written| (written.file.as_str(), written.size)).collect();
    assert_eq!(shipped, [("stream_360p_0.ts", 3), ("stream_360p_1.ts", 5)]);

    let described: Vec<_> = package.segments().map(|segment| (segment.duration, segment.size)).collect();
    assert_eq!(described, [(6.0, 3), (4.0, 5)]);
    assert_eq!((package.size(), package.manifests.len(), package.files().count()), (8, 0, 2));
    assert!(!bench.out().join("master.m3u8").exists());
}

#[utopia_async::test]
async fn a_failure_carries_the_command_and_its_complaint() {
    let bench = Bench::new("echo 'Invalid data found' >&2; exit 3").await;
    let failure = bench.failure(None).await;
    let binary = fixture("ffmpeg");
    assert_eq!(failure.message, format!("Command \"{binary}\" failed with exit code 3"));
    assert_eq!((failure.output.as_str(), failure.cause), ("Invalid data found", Cause::Exit(3)));
    assert_eq!(failure.command[0], binary);

    let missing = FFmpeg::new().binary("/nowhere/ffmpeg");
    assert!(!missing.available().await);
    let probe = FFprobe::new().binary("/nowhere/ffprobe").read(bench.media.path()).await.unwrap_err();
    assert_eq!(probe.to_string(), "Unable to start \"/nowhere/ffprobe\": No such file or directory (os error 2)");
    assert!(matches!(probe, Error::Runtime(failure) if failure.cause == Cause::Start));

    // What a machine out of memory does to it.
    let killed = Bench::new("kill -9 $$").await.failure(None).await;
    assert_eq!(killed.cause, Cause::Signal(9));
}

#[utopia_async::test]
async fn trouble_with_the_directory_is_not_taken_for_the_listeners_choice() {
    let bench = Bench::new("rm -r \"$dir\"; echo progress=continue; sleep 5").await;
    let failure = bench.failure(Some(20)).await;
    assert!(failure.message.starts_with("unable to watch"), "{}", failure.message);
    assert_eq!(failure.cause, Cause::Output);
}

#[utopia_async::test]
async fn a_long_tag_does_not_break_the_answer() {
    let bench = Bench::new("").await;
    let source = bench.dir.path().join("source.mp4");
    let info =
        INFO.replace("\"duration\"", &format!("\"tags\":{{\"comment\":\"{}\"}},\"duration\"", "x".repeat(200_000)));
    std::fs::write(bench.dir.path().join("source.mp4.json"), info).unwrap();
    let info = FFprobe::new().binary(fixture("ffprobe")).read(source.to_str().unwrap()).await.unwrap();
    assert_eq!(info.tags["comment"].len(), 200_000);
}

#[utopia_async::test]
async fn a_source_does_not_print_its_credentials() {
    let probe = FFprobe::new().binary(fixture("ffprobe"));
    let media = probe.open("https://user:secret@example.com/film?sig=secret").await;
    // The stand-in knows no such host, so the answer is given to a file instead.
    assert!(!format!("{:?}", media.unwrap_err()).contains("secret"));
    let bench = Bench::new("").await;
    let info = INFO.replace("\"duration\"", "\"filename\":\"https://user:secret@s3/a.mp4?sig=secret\",\"duration\"");
    std::fs::write(bench.dir.path().join("source.mp4.json"), info).unwrap();
    let media = probe.open(bench.media.path()).await.unwrap();
    assert_eq!(media.info().raw["format"]["filename"], "https://s3/a.mp4");
}

#[utopia_async::test]
async fn a_failure_keeps_credentials_to_itself() {
    let access = Access::new().header("Authorization", "Bearer secret").unwrap();
    let probe = FFprobe::new().binary(fixture("ffprobe")).access(access);
    let Err(Error::Runtime(failure)) = probe.read("https://example.com/v.mp4?sig=secret").await else {
        panic!("a failure")
    };
    let command = failure.command.join(" ");
    assert!(command.ends_with("-headers *** -i https://example.com/v.mp4"), "{command}");
}

#[utopia_async::test]
async fn a_command_that_runs_too_long_is_asked_to_stop() {
    let bench =
        Bench::new("trap 'echo stopping >&2; exit 5' TERM; echo working >&2; while :; do sleep 0.05; done").await;
    let failure = bench.failure(Some(1)).await;
    assert!(failure.message.ends_with("timed out after 1s"), "{}", failure.message);
    assert_eq!((failure.output.as_str(), failure.cause), ("working\nstopping", Cause::Timeout));
}

#[utopia_async::test]
async fn a_command_that_will_not_stop_is_killed() {
    let bench = Bench::new("trap '' TERM; while :; do sleep 0.05; done").await;
    let started = Instant::now();
    assert_eq!(bench.failure(Some(1)).await.cause, Cause::Timeout);
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[utopia_async::test]
async fn a_limit_too_long_to_reach_is_none() {
    let bench = Bench::new("exit 3").await;
    assert_eq!(bench.failure(Some(u64::MAX)).await.cause, Cause::Exit(3));
}

#[utopia_async::test]
async fn a_listener_stops_the_run() {
    let script =
        "echo $$ > \"$dir/pid\"; echo out_time_us=5000000; echo progress=continue; while :; do sleep 0.05; done";
    let bench = Bench::new(script).await;
    let mut recorder = Recorder { stop: Some(50.0), ..Recorder::default() };
    let error = bench.pack(Some(20), &mut recorder).await.unwrap_err();
    assert!(matches!(&error, Error::Interrupted(cause) if cause.to_string() == "enough"), "{error:?}");
    let pid = std::fs::read_to_string(bench.out().join("pid")).unwrap();
    assert!(!PathBuf::from(format!("/proc/{}", pid.trim())).exists());
}

#[utopia_async::test]
async fn output_without_line_breaks_is_not_held_forever() {
    let bench = Bench::new("head -c 200000 /dev/zero | tr '\\0' x >&2; exit 1").await;
    let mut recorder = Recorder::default();
    assert!(bench.pack(Some(20), &mut recorder).await.is_err());
    assert_eq!(recorder.log.iter().map(String::len).sum::<usize>(), 200_000);
    assert!(recorder.log.len() > 1);
}

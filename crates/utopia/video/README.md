# Utopia Video

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Video for adaptive streaming, on ffmpeg: media details, HLS, DASH and CMAF ladders, stills, sprite sheets and WebVTT subtitles.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-video = { git = "https://github.com/appwrite/appwrite" }
```

`ffmpeg` and `ffprobe` must be on the `PATH`, or named with `binary()`. Version 7.1 or later is needed to size the ranges an http(s) source is read in, and makes sprite sheets several times faster; everything else works on 6.1.

`utopia-video` runs ffmpeg and describes what comes out. Storing and serving the files is the caller's job.

Jobs run on the [`utopia-async`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/async) runtime. The crate builds on Unix.

## Read a file

`FFprobe` opens a local file or an http(s) URL.

```rust,no_run
use utopia_video::FFprobe;

#[utopia_async::main]
async fn main() -> utopia_video::Result<()> {
    let media = FFprobe::new().open("/path/to/video.mp4").await?;
    println!("{:?} seconds", media.info().duration);
    Ok(())
}
```

## Package a ladder

One ffmpeg run encodes every rung and cuts it into segments. `Hls`, `Dash` and `Dash::cmaf()` (fMP4 segments with both an HLS and a DASH manifest) are the outputs. A rung is a frame size and the picture's bitrate; sound is encoded once for all of them, at the bitrate of the `Format`.

```rust,no_run
use std::path::Path;
use utopia_video::{Dash, FFmpeg, FFprobe, Format, Ladder, Representation};

#[utopia_async::main]
async fn main() -> utopia_video::Result<()> {
    let media = FFprobe::new().open("/path/to/video.mp4").await?;
    let ladder = Ladder::new(Format::x264().crf(22).audio_bitrate(128), Dash::cmaf())
        .rung(Representation::new(640, 360, 800)?)
        .rung(Representation::new(1280, 720, 2538)?);
    let package = FFmpeg::new().pack(&media, &ladder, Path::new("/path/to/output"), &mut ()).await?;
    for segment in package.segments() {
        println!("{} lasts {} seconds", segment.file, segment.duration);
    }
    Ok(())
}
```

## Encrypt a package

`Shaka` packages with [Shaka Packager](https://github.com/shaka-project/shaka-packager), which encrypts what ffmpeg encodes: ffmpeg writes each rung to a file, and the packager cuts those into segments. `Dash` is encrypted as `cenc` and `Dash::cmaf()` as `cbcs`, which Apple devices play. HLS on transport streams cannot be encrypted. The key reaches the packager in a file only the job can read, never on its command line. The package that comes back says which key ID it is encrypted with and what each DRM system is told, and a job whose package is not encrypted with the key it was given fails.

```rust,no_run
use std::path::Path;
use utopia_video::{Dash, FFmpeg, FFprobe, Format, Key, Ladder, Protection, Representation, Scheme, Shaka};

#[utopia_async::main]
async fn main() -> utopia_video::Result<()> {
    let media = FFprobe::new().open("/path/to/video.mp4").await?;
    let ladder = Ladder::new(Format::x264().crf(22).audio_bitrate(128), Dash::new())
        .rung(Representation::new(1280, 720, 2538)?);
    let key = Key::new("0123456789abcdef0123456789abcdef", "00112233445566778899aabbccddeeff", None)?;
    let protection = Protection::new(Scheme::Cenc, key)?;
    let output = Path::new("/path/to/output");
    let package = Shaka::new().pack(&FFmpeg::new(), &media, &ladder, &protection, output, &mut ()).await?;
    assert!(package.encrypted("0123456789abcdef0123456789abcdef"));
    Ok(())
}
```

## Follow a job

The last argument is a `Listener`. It hears about progress and, when `SEGMENTS` is on, about each segment once it is finished, which it may upload and delete while the job goes on. An error it returns stops the job. Dropping the future kills ffmpeg.

```rust
use utopia_video::{Interrupt, Listener, Progress, Written};

struct Upload;

impl Listener for Upload {
    const SEGMENTS: bool = true;

    async fn progress(&mut self, progress: Progress) -> Result<(), Interrupt> {
        println!("{:.0}%", progress.percent);
        Ok(())
    }

    async fn segment(&mut self, segment: Written) -> Result<(), Interrupt> {
        println!("{} is {} bytes", segment.file, segment.size);
        Ok(())
    }
}
```

## Pull pictures and subtitles

`grab` writes one still, `tile` writes sprite sheets with their WebVTT thumbnail track, and `subtitles` extracts text subtitle tracks as WebVTT, reading the source once for all of them.

```rust,no_run
use std::path::Path;
use std::time::Duration;
use utopia_video::{FFmpeg, FFprobe, Thumb, Tile};

#[utopia_async::main]
async fn main() -> utopia_video::Result<()> {
    let media = FFprobe::new().open("/path/to/video.mp4").await?;
    let ffmpeg = FFmpeg::new();
    ffmpeg.grab(&media, &Thumb::new().time(Duration::from_secs(3)), Path::new("/path/to/still.jpg")).await?;
    let tile = Tile::new().interval(Duration::from_secs(5))?;
    let sheets = ffmpeg.tile(&media, &tile, Path::new("/path/to/sheets"), &mut ()).await?;
    println!("{} sheets", sheets.images.len());
    Ok(())
}
```

## Tell failures apart

`Error::Runtime` carries a `Failure`, and its `cause` says what happened: `Cause::Exit` is ffmpeg's own verdict, while `Cause::Signal`, `Cause::Timeout` and `Cause::Start` say nothing about the source, so the job may be worth another try.

## Read untrusted sources

ffmpeg follows references inside some inputs: a playlist opens the files and URLs it lists. By default a source is only read as a container that holds its media itself, over the protocols its kind needs. `Access`, set on `FFprobe`, narrows that further, and carries the options and headers an http(s) source is asked with. Every job on the opened source keeps to it. `Access::unrestricted()` lifts the limits, for sources you trust.

- Set `FFmpeg::timeout`: an encode may run for as long as it needs otherwise.
- `Tile::limit` and `FFmpeg::tracks` bound the thumbnails and the audio tracks a source can ask for.
- Headers are sent to every host a request is redirected to. They and the URL can be read in the process list while ffmpeg runs.

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/video`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/video). Run these commands from a checkout of it. The [contributing guide](https://utopia-rs.dev/contributing) covers each step.

### Test

```bash
cargo test -p utopia-video
cargo test -p utopia-video --test ffmpeg -- --ignored # needs ffmpeg
cargo test -p utopia-video --test shaka -- --ignored # needs ffmpeg and Shaka Packager
cargo clippy -p utopia-video --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

The crate ports the PHP library [utopia-php/video](https://github.com/utopia-php/video). `tests/commands.rs` holds the ffmpeg commands, which are those the PHP library builds except where the [crate documentation](https://github.com/appwrite/appwrite/blob/main/crates/utopia/video/src/lib.rs) lists a difference.

## License

MIT. See [LICENSE](LICENSE).

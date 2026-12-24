# Utopia Video

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Video for adaptive streaming, on ffmpeg: media details, HLS, DASH and CMAF ladders, stills, sprite sheets and WebVTT subtitles.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-video = { git = "https://github.com/appwrite/appwrite" }
```

`ffmpeg` and `ffprobe` must be on the `PATH`, or named with `binary()`. Version 7.1 or later is needed to size the ranges an http(s) source is read in; everything else works on 6.1.

`utopia-video` runs ffmpeg and describes what comes out. Storing and serving the files is the caller's job.

## Read a file

`FFprobe` opens a local file or an http(s) URL.

```rust
use utopia_video::FFprobe;

let media = FFprobe::new().open("/path/to/video.mp4").await?;
println!("{} seconds", media.info().duration);
```

## Package a ladder

One ffmpeg run encodes every rung and cuts it into segments. `Hls`, `Dash` and `Dash::cmaf()` (fMP4 segments with both an HLS and a DASH manifest) are the outputs.

```rust
use std::path::Path;
use utopia_video::{Dash, FFmpeg, Format, Ladder, Representation};

let ladder = Ladder::new(Format::x264().crf(22), Dash::cmaf())
    .rung(Representation::new(640, 360, 800, 96)?)
    .rung(Representation::new(1280, 720, 2538, 128)?);
let package = FFmpeg::new().pack(&media, &ladder, Path::new("/path/to/output"), &mut ()).await?;
for segment in package.segments() {
    println!("{} lasts {} seconds", segment.file, segment.duration);
}
```

The last argument is a `Listener`: it hears about progress and each finished segment while the job runs, and stops it by returning an error. Dropping the future kills ffmpeg.

## Pull pictures and subtitles

`grab` writes one still, `tile` writes sprite sheets with their WebVTT thumbnail track, and `subtitle` extracts a text subtitle track as WebVTT.

```rust
use std::path::Path;
use utopia_video::{FFmpeg, Thumb, Tile};

let ffmpeg = FFmpeg::new();
ffmpeg.grab(&media, &Thumb::new().time(3.0)?, Path::new("/path/to/still.jpg")).await?;
let sheets = ffmpeg.tile(&media, &Tile::new().interval(5.0)?, Path::new("/path/to/sheets")).await?;
```

## Read untrusted sources

ffmpeg follows references inside some inputs: a playlist opens the files and URLs it lists. `Access` limits the demuxers and protocols ffmpeg and ffprobe may use, and carries the options and headers an http(s) source is asked with. Set it on both.

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/video`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/video). Run these commands from a checkout of it. The [contributing guide](https://utopia-rs.dev/contributing) covers each step.

### Test

```bash
cargo test -p utopia-video
cargo test -p utopia-video --test ffmpeg -- --ignored # needs ffmpeg
cargo clippy -p utopia-video --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

The crate ports `packages/video`. It runs the same ffmpeg commands, argument for argument: `tests/commands.rs` checks them against the ones the PHP library builds.

## License

BSD-3-Clause. See [LICENSE](LICENSE).

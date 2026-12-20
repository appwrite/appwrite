<?php

declare(strict_types=1);

namespace Utopia\Video\Adapter;

use Utopia\Video\Adapter;
use Utopia\Video\Cue;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Info;
use Utopia\Video\Manifest;
use Utopia\Video\Output;
use Utopia\Video\Package;
use Utopia\Video\Progress;
use Utopia\Video\Protection;
use Utopia\Video\Pssh;
use Utopia\Video\Segment;
use Utopia\Video\Source;
use Utopia\Video\Spritesheet;
use Utopia\Video\Thumb;
use Utopia\Video\Tile;
use Utopia\Video\Track;
use Utopia\Video\Variant;
use Utopia\Video\Written;

/**
 * A backend that pretends, so tests do not need real tools.
 *
 * It writes small placeholder files and returns results shaped like the real
 * thing, which is enough to exercise a pipeline end to end — including progress
 * events and job restarts — on a machine with no ffmpeg installed. Useful in
 * this library's own unit suite, and to anyone testing code built on top.
 *
 * Because it encodes as well as packages, a Packager given only a Mock always
 * takes the single-pass route.
 *
 * A protected output comes back described as encrypted with the key it was
 * given, with placeholder signalling for each system, so code that handles a
 * protected package can be proved without a packager that really encrypts.
 */
class Mock extends Adapter implements Encoder, Protector, Probe
{
    use Job;

    protected const NAME = 'mock';

    /** Seconds the pretend source lasts. */
    private float $duration = 8.0;

    private int $width = 640;

    private int $height = 480;

    private bool $audio = true;

    /** Text subtitle tracks the pretend source carries, numbered after the audio one. */
    private int $subtitles = 0;

    /**
     * Describe the source this Mock should pretend to have been given.
     */
    public function pretend(
        float $duration = 8.0,
        int $width = 640,
        int $height = 480,
        bool $audio = true,
        int $subtitles = 0,
    ): static {
        $this->duration = $duration;
        $this->width = $width;
        $this->height = $height;
        $this->audio = $audio;
        $this->subtitles = $subtitles;

        return $this;
    }

    public function read(string $path): Info
    {
        $this->source($path);

        return new Info(
            duration: $this->duration,
            format: 'mock',
            hasVideo: $this->width > 0 && $this->height > 0,
            hasAudio: $this->audio,
            width: $this->width > 0 ? $this->width : null,
            height: $this->height > 0 ? $this->height : null,
            fps: 25.0,
            videoCodec: $this->width > 0 ? 'h264' : null,
            audioCodec: $this->audio ? 'aac' : null,
            audioTracks: $this->audio ? [['codec' => 'aac', 'language' => 'und']] : [],
            tracks: $this->tracks(),
        );
    }

    public function valid(string $path): bool
    {
        return Source::reachable($path) && $this->duration > 0;
    }

    public function info(): ?Info
    {
        $first = $this->inputs[0]['path'] ?? null;

        return $first === null ? null : $this->read($first);
    }

    public function encode(string $path): string
    {
        $source = $this->opened();

        if (\count($this->reps) > 1) {
            throw new Input(self::NAME.': encode() writes a single file; use pack() for a ladder');
        }

        $this->directory(\dirname($path));

        try {
            $this->progress();

            \file_put_contents($path, 'mock encode of '.\basename($source));

            $path = $this->wrote($path);
            $this->reportSuccess(self::NAME.': encoded '.$path);

            return $path;
        } finally {
            // Both terminals end the job, as in the real adapters.
            $this->done();
        }
    }

    public function pack(string $dir): Package
    {
        if ($this->inputs === []) {
            throw new Input(self::NAME.': no source has been opened');
        }

        if (!$this->target instanceof \Utopia\Video\Output) {
            throw new Unsupported(self::NAME.': no output format has been set');
        }

        if ($this->reps === []) {
            throw new Unsupported(self::NAME.': at least one representation is required');
        }

        $output = $this->target;
        $dir = $this->directory($dir);

        try {
            return $this->packed($dir, $output);
        } finally {
            // The job is over, so the next open() starts a new one.
            $this->done();
        }
    }

    /**
     * The pretend package itself, kept apart so pack() can end the job whatever
     * happens here.
     */
    private function packed(string $dir, Output $output): Package
    {
        $this->progress();

        $protection = $output->protection();
        $variants = [];

        foreach ($this->reps as $position => $rep) {
            $segments = [];

            foreach ([0, 1] as $number) {
                $file = $output->base().'_'.$rep->name.'_'.$number.'.ts';
                $path = $dir.'/'.$file;
                \file_put_contents($path, 'mock segment');
                $size = (int) \filesize($path);

                // Reported as each is finished, like the real backend, so a
                // listener that ships and deletes segments can be proved here.
                $this->emit(Observable::SEGMENT, new Written($file, $path, $size));

                $segments[] = new Segment(
                    variant: (string) $position,
                    file: $file,
                    path: $path,
                    duration: $this->duration / 2,
                    number: $number,
                    size: $size,
                );
            }

            $variants[] = new Variant(
                id: (string) $position,
                type: Track::VIDEO,
                bandwidth: $rep->video * 1000,
                width: $rep->width,
                height: $rep->height,
                target: $output->duration(),
                segments: $segments,
                kid: $protection?->key->id,
            );
        }

        $manifests = [];

        if ($output->keeps()) {
            $master = $dir.'/'.$output->base().'.m3u8';
            \file_put_contents($master, "#EXTM3U\n");
            $manifests[] = new Manifest(Manifest::HLS, $master, true);
        }

        $this->reportSuccess(self::NAME.': packed '.$dir);

        return new Package(
            variants: $variants,
            manifests: $manifests,
            metadata: ['duration' => $this->duration],
            duration: $this->duration,
            scheme: $protection?->scheme,
            pssh: $protection instanceof \Utopia\Video\Protection ? \array_map(
                static fn (string $system): Pssh => new Pssh(
                    system: $system,
                    box: \base64_encode('mock pssh for '.$system),
                    header: $system === Protection::PLAYREADY ? \base64_encode('mock header') : '',
                ),
                $protection->systems,
            ) : [],
        );
    }

    public function grab(string $path, string $output, ?Thumb $options = null): string
    {
        $this->source($path);

        if ($this->width <= 0 || $this->height <= 0) {
            throw new Input(self::NAME.': source "'.Source::name($path).'" carries no image to grab');
        }

        $this->directory(\dirname($output));

        \file_put_contents($output, 'mock still');

        $output = $this->wrote($output);
        $this->reportSuccess(self::NAME.': grabbed '.$output);

        return $output;
    }

    public function subtitle(string $path, int $stream, string $output, ?int $timeout = null): string
    {
        $this->source($path);
        $found = array_any($this->tracks(), fn (\Utopia\Video\Track $track): bool => $track->index === $stream && $track->type === Track::SUBTITLE);

        if (! $found) {
            throw new Input(self::NAME.': source "'.Source::name($path).'" has no subtitle stream '.$stream);
        }

        $this->directory(\dirname($output));

        \file_put_contents($output, "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nmock cue\n");

        $output = $this->wrote($output);
        $this->reportSuccess(self::NAME.': extracted subtitle stream '.$stream.' to '.$output);

        return $output;
    }

    public function tile(string $path, string $dir, ?Tile $options = null): Spritesheet
    {
        $this->source($path);
        $options ??= new Tile();

        // The same refusals the real adapter makes, so code proved against this
        // double behaves the same way once ffmpeg is behind it.
        if ($this->width <= 0 || $this->height <= 0) {
            throw new Input(self::NAME.': source "'.Source::name($path).'" carries no video to tile');
        }

        if ($this->duration <= 0) {
            throw new Input(self::NAME.': source "'.Source::name($path).'" has no measurable duration');
        }

        $dir = $this->directory($dir);

        $interval = $options->every($this->duration);
        $width = $options->size();
        $height = (int) \round($width / ($this->width / $this->height));

        $file = $options->base().'1.jpg';
        \file_put_contents($dir.'/'.$file, 'mock sheet');

        $cues = [];
        $thumbs = (int) \ceil($this->duration / $interval);

        for ($index = 0; $index < $thumbs && $index < $options->cells(); $index++) {
            $cues[] = new Cue(
                start: $index * $interval,
                end: \min(($index + 1) * $interval, $this->duration),
                file: $file,
                x: ($index % $options->columns()) * $width,
                y: \intdiv($index, $options->columns()) * $height,
                width: $width,
                height: $height,
            );
        }

        $vtt = null;

        if ($options->writes()) {
            $vtt = $dir.'/'.$options->base().'.vtt';
            \file_put_contents($vtt, new Spritesheet([$dir.'/'.$file], $cues)->render());
        }

        $this->reportSuccess(self::NAME.': tiled '.$dir);

        return new Spritesheet([$dir.'/'.$file], $cues, $vtt, $width, $height);
    }

    protected function prober(): Probe
    {
        return $this->prober ?? $this;
    }

    /**
     * Emits the same shape of progress a real backend would.
     *
     * Progress is structured data rather than commentary, so it is reported at
     * every level; the log line is commentary, so a quiet backend withholds it.
     */
    private function progress(): void
    {
        foreach ([25.0, 50.0, 100.0] as $percent) {
            $this->emit(Observable::PROGRESS, new Progress(
                percent: $percent,
                time: $this->duration * ($percent / 100),
            ));
        }

        if ($this->level !== self::QUIET) {
            $this->emit(Observable::LOG, self::NAME.': done');
        }
    }

    /**
     * @return list<Track>
     */
    private function tracks(): array
    {
        $tracks = [];

        if ($this->width > 0 && $this->height > 0) {
            $tracks[] = new Track(index: 0, type: Track::VIDEO, codec: 'h264');
        }

        if ($this->audio) {
            $tracks[] = new Track(index: \count($tracks), type: Track::AUDIO, codec: 'aac');
        }

        for ($i = 0; $i < $this->subtitles; $i++) {
            $tracks[] = new Track(index: \count($tracks), type: Track::SUBTITLE, codec: 'subrip', language: 'und');
        }

        return $tracks;
    }
}

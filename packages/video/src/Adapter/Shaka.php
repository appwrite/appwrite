<?php

declare(strict_types=1);

namespace Utopia\Video\Adapter;

use Utopia\Video\Adapter;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Info;
use Utopia\Video\Manifest;
use Utopia\Video\Name;
use Utopia\Video\Output\Cmaf;
use Utopia\Video\Output\Dash;
use Utopia\Video\Package;
use Utopia\Video\Parser\Mpd;
use Utopia\Video\Protection;
use Utopia\Video\Track;
use Utopia\Video\Variant;
use Utopia\Video\Written;

/**
 * Shaka Packager: segments already encoded files into DASH or CMAF, in the
 * clear or encrypted.
 *
 * It cannot encode, so the Packager facade encodes each rung first and hands
 * this adapter one finished file per rung. What it adds over ffmpeg's muxers
 * is encryption: both Common Encryption schemes, `cbcs` included, which no
 * ffmpeg muxer writes, with every system's signalling in the init segments
 * and in the manifest.
 *
 * The package comes out shaped like ffmpeg's: the same segment names, one
 * stream per rung's video followed by one per audio track, numbered in that
 * order, and a static manifest the parser reads back.
 *
 * Keys never reach its command line, where any process on the machine could
 * read them. They go into a flag file only this process can read, removed as
 * soon as the run ends.
 */
class Shaka extends Adapter implements Protector
{
    use Job;

    protected const NAME = 'shaka';

    protected const BINARY = 'packager';

    /**
     * Shaka's name for each system. Clear Key reads the W3C common PSSH box,
     * which is what Shaka calls CommonSystem.
     */
    private const array SYSTEMS = [
        Protection::WIDEVINE => 'Widevine',
        Protection::PLAYREADY => 'PlayReady',
        Protection::FAIRPLAY => 'FairPlay',
        Protection::CLEARKEY => 'CommonSystem',
    ];

    public function pack(string $dir): Package
    {
        try {
            return $this->package($dir);
        } finally {
            // The job is over however it ends, refused or not, so the next
            // open() starts a new one rather than adding to this one.
            $this->done();
        }
    }

    private function package(string $dir): Package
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

        if (! $output instanceof Dash) {
            throw new Unsupported(
                self::NAME.': writes DASH and CMAF only; '.\strtoupper($output->type())
                .' segments are MPEG-TS, which ffmpeg packages',
            );
        }

        if (\count($this->inputs) !== \count($this->reps)) {
            throw new Input(
                self::NAME.': packages one encoded file per representation; got '
                .\count($this->inputs).' files for '.\count($this->reps).' representations',
            );
        }

        return $this->packed($this->directory($dir), $output);
    }

    private function packed(string $dir, Dash $output): Package
    {
        $info = $this->prober()->read($this->inputs[0]['path']);
        $streams = $this->streams($info, $output, $dir);

        $args = [$this->binary];

        foreach ($streams as $stream) {
            $args[] = $stream['descriptor'];
        }

        \array_push(
            $args,
            '--segment_duration',
            self::number($output->duration()),
            // Without it a templated manifest is written as a live one, with an
            // availability window, which no on-demand player should be handed.
            '--generate_static_live_mpd',
            '--mpd_output',
            $dir.'/'.$output->manifestFile(),
        );

        if ($output instanceof Cmaf) {
            \array_push(
                $args,
                '--hls_master_playlist_output',
                $dir.'/'.$output->masterFile(),
                '--hls_playlist_type',
                'VOD',
            );
        }

        if (! \in_array($this->level, [self::INFO, self::VERBOSE, self::DEBUG], true)) {
            $args[] = '--quiet';
        }

        $protection = $output->protection();
        $secret = null;

        if ($protection instanceof \Utopia\Video\Protection) {
            $secret = $this->secret($dir, $protection);

            \array_push(
                $args,
                '--flagfile',
                $secret,
                '--protection_scheme',
                $protection->scheme,
                '--protection_systems',
                \implode(',', \array_map(
                    static fn (string $system): string => self::SYSTEMS[$system],
                    $protection->systems,
                )),
                // Encrypted from the first sample: a clear lead would put the
                // opening seconds of every video out for anyone to take.
                '--clear_lead',
                '0',
            );

            if ($output instanceof Cmaf && \in_array(Protection::FAIRPLAY, $protection->systems, true)) {
                \array_push($args, '--hls_key_uri', 'skd://'.$protection->key->id);
            }
        }

        foreach ($output->extra() as $param) {
            $args[] = $param;
        }

        // Only watched when someone is listening, as with ffmpeg.
        $watcher = ($this->listeners[Observable::SEGMENT] ?? []) === []
            ? null
            : new Watcher($dir, function (Written $written): void {
                $this->emit(Observable::SEGMENT, $written);
            });

        $log = function (string $line): void {
            if (\trim($line) !== '') {
                $this->emit(Observable::LOG, $line);
            }
        };

        try {
            // Shaka reports no progress, so finished segments are looked for on
            // a timer instead of after each progress block.
            $this->process($args, $log, $log, null, $watcher instanceof \Utopia\Video\Adapter\Watcher ? static function () use ($watcher): void {
                $watcher->scan();
            } : null);
        } finally {
            if ($secret !== null) {
                @\unlink($secret);
            }
        }

        // Only a run that succeeded has a last segment worth reporting.
        $watcher?->scan(final: true);

        $package = $this->result($dir, $output, $info, $streams, $watcher?->ledger() ?? []);
        $this->reportSuccess(self::NAME.': packed '.$dir);

        return $package;
    }

    /**
     * One stream descriptor per output stream: each rung's video, then every
     * audio track of the first input, which carries all of the source's tracks.
     * That is the order ffmpeg maps them in, so stream numbers mean the same
     * thing whichever backend packaged.
     *
     * @return list<array{descriptor: string, init: string}>
     *
     * @throws Input
     */
    private function streams(Info $info, Dash $output, string $dir): array
    {
        $streams = [];
        $number = 0;

        foreach ($this->inputs as $position => $input) {
            if (! $info->hasVideo || ! $this->reps[$position]->scaled()) {
                continue;
            }

            $streams[] = $this->stream($input['path'], 'video', $number++, $output, $dir);
        }

        $tracks = $info->tracks(Track::AUDIO);

        if ($tracks === [] && $info->hasAudio) {
            $streams[] = $this->stream($this->inputs[0]['path'], 'audio', $number, $output, $dir, '');
        }

        foreach ($tracks as $track) {
            $streams[] = $this->stream(
                $this->inputs[0]['path'],
                (string) $track->index,
                $number++,
                $output,
                $dir,
                Name::language($track->language ?? ''),
            );
        }

        if ($streams === []) {
            throw new Input(self::NAME.': the inputs carry neither video nor audio to package');
        }

        return $streams;
    }

    /**
     * @param  string|null  $language  Null for video. For audio, the tag that
     *                                 names its playlist, or empty for none.
     * @return array{descriptor: string, init: string}
     *
     * @throws Input
     */
    private function stream(string $path, string $selector, int $number, Dash $output, string $dir, ?string $language = null): array
    {
        // ffmpeg's muxer gives both kinds of segment the .m4s extension, so the
        // same pattern names them the same way here.
        $init = self::resolve($output->initPattern(), $number);
        $media = self::resolve($output->mediaPattern(), $number);

        if (\str_contains($init, '$')) {
            throw new Input(self::NAME.': the initialisation segment name "'.$init.'" can only use $RepresentationID$ and $ext$');
        }

        if (! \str_contains($media, '$Number') && ! \str_contains($media, '$Time')) {
            throw new Input(self::NAME.': the media segment name "'.$media.'" needs $Number$ or $Time$');
        }

        // The language is read from the file itself, which ffmpeg tagged when it
        // encoded the rung; a descriptor naming "und" would be refused.
        $fields = [
            'in' => $path,
            'stream' => $selector,
            'init_segment' => $dir.'/'.$init,
            'segment_template' => $dir.'/'.$media,
        ];

        if ($output instanceof Cmaf) {
            $fields['playlist_name'] = $output->base().'_'.$number.'.m3u8';

            if ($language !== null) {
                $fields['hls_group_id'] = 'audio';
                $fields['hls_name'] = $language !== '' ? $language : 'audio_'.$number;
            }
        }

        $parts = [];

        foreach ($fields as $name => $value) {
            // Fields are joined with commas, so a value carrying one would end
            // its field early and start another.
            if (\str_contains($value, ',')) {
                throw new Input(self::NAME.': "'.$value.'" cannot be packaged: its path carries a comma');
            }

            $parts[] = $name.'='.$value;
        }

        return ['descriptor' => \implode(',', $parts), 'init' => $init];
    }

    /**
     * A filename pattern written for ffmpeg's muxer, made concrete for one stream.
     */
    private static function resolve(string $pattern, int $number): string
    {
        return \str_replace(['$RepresentationID$', '$ext$'], [(string) $number, 'm4s'], $pattern);
    }

    /**
     * Writes the key to a flag file only this process can read.
     *
     * Named with a leading dot, which keeps it out of the segments a watcher
     * reports, and placed beside the output rather than in a shared temporary
     * directory.
     *
     * @throws Runtime
     */
    private function secret(string $dir, Protection $protection): string
    {
        $path = \tempnam($dir, '.keys');

        if ($path === false) {
            throw new Runtime(self::NAME.': unable to create a key file in "'.$dir.'"');
        }

        @\chmod($path, 0o600);

        $key = 'label=:key_id='.$protection->key->id.':key='.$protection->key->value();

        // cenc draws an IV per sample. One supplied here would be shared by every
        // track under the same key, which repeats the keystream.
        if ($protection->scheme === Protection::CBCS && $protection->key->iv !== null) {
            $key .= ':iv='.$protection->key->iv;
        }

        $written = \file_put_contents($path, "--enable_raw_key_encryption\n--keys=".$key."\n");

        if ($written === false) {
            @\unlink($path);

            throw new Runtime(self::NAME.': unable to write the key file');
        }

        return $path;
    }

    /**
     * Reads back what was written and describes it.
     *
     * @param  list<array{descriptor: string, init: string}>  $streams
     * @param  array<string, int>  $shipped  Segments reported while the run went on.
     */
    private function result(string $dir, Dash $output, Info $info, array $streams, array $shipped): Package
    {
        $mpd = $dir.'/'.$output->manifestFile();
        $read = Mpd::read($mpd, $dir, $shipped);
        $manifests = [new Manifest(Manifest::DASH, $mpd, true)];

        if ($output instanceof Cmaf) {
            $master = $dir.'/'.$output->masterFile();

            if (\is_file($master)) {
                $manifests[] = new Manifest(Manifest::HLS, $master, true);

                $playlists = \array_filter(\glob($dir.'/*.m3u8') ?: [], static fn (string $path): bool => $path !== $master);
                \sort($playlists);

                foreach ($playlists as $playlist) {
                    $manifests[] = new Manifest(Manifest::HLS, $playlist);
                }
            }
        }

        // Shaka puts tracks that share a language into one adaptation set, so
        // the manifest can list them out of order. They are put back in the
        // order they were described, which is the order of their numbers.
        $order = [];

        foreach ($streams as $number => $stream) {
            $order[$stream['init']] = $number;
        }

        $variants = $read['variants'];
        \usort(
            $variants,
            static fn (Variant $a, Variant $b): int => self::position($a, $order) <=> self::position($b, $order),
        );

        $metadata = $read['metadata'];
        $duration = \is_float($metadata['duration'] ?? null) && $metadata['duration'] > 0
            ? $metadata['duration']
            : $info->duration;
        $metadata['duration'] = $duration;

        if (! $output->keeps()) {
            foreach ($manifests as $manifest) {
                @\unlink($manifest->path);
            }

            $manifests = [];
        }

        return new Package(
            variants: $variants,
            manifests: $manifests,
            metadata: $metadata,
            duration: $duration,
            scheme: $read['protection']['scheme'],
            pssh: $read['protection']['pssh'],
        );
    }

    /**
     * @param  array<string, int>  $order
     */
    private static function position(Variant $variant, array $order): int
    {
        foreach ($variant->segments as $segment) {
            if ($segment->init) {
                return $order[$segment->file] ?? PHP_INT_MAX;
            }
        }

        return PHP_INT_MAX;
    }
}

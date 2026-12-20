<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\TestCase;
use Utopia\Video\Adapter;
use Utopia\Video\Adapter\Probe;
use Utopia\Video\Adapter\Shaka;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Info;
use Utopia\Video\Key;
use Utopia\Video\Output\Cmaf;
use Utopia\Video\Output\Dash;
use Utopia\Video\Output\Hls;
use Utopia\Video\Package;
use Utopia\Video\Protection;
use Utopia\Video\Representation;
use Utopia\Video\Track;
use Utopia\Video\Written;

/**
 * The Shaka adapter's side of the bargain, against a stand-in for its binary
 * that records how it was called. The real binary is exercised by the e2e
 * suite; this is where the command line and the key file are pinned down.
 */
final class ShakaTest extends TestCase
{
    private const string KID = '9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e';

    private const string VALUE = '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c';

    private const string IV = 'd58ce954203b7c9a9a9d467f59839249';

    private string $dir;

    private string $binary;

    protected function setUp(): void
    {
        $dir = \sys_get_temp_dir().'/utopia-shaka-'.\bin2hex(\random_bytes(6));
        \mkdir($dir.'/out', 0o755, true);
        $this->dir = $dir;

        $this->binary = $dir.'/packager';
        \file_put_contents($this->binary, "#!/bin/sh\nexec ".\escapeshellarg(PHP_BINARY).' '.\escapeshellarg(__DIR__.'/packager.php')." \"\$@\"\n");
        \chmod($this->binary, 0o755);

        foreach (['360p.mp4', '720p.mp4', 'broken.mp4'] as $file) {
            \file_put_contents($dir.'/'.$file, 'encoded');
        }
    }

    protected function tearDown(): void
    {
        $this->remove($this->dir);
    }

    private function remove(string $dir): void
    {
        foreach (\scandir($dir) ?: [] as $name) {
            if ($name === '.' || $name === '..') {
                continue;
            }

            $path = $dir.'/'.$name;
            \is_dir($path) ? $this->remove($path) : \unlink($path);
        }

        @\rmdir($dir);
    }

    /**
     * A source of one picture and two dubs, numbered as ffprobe numbers them.
     */
    private function shaka(?string $level = null): Shaka
    {
        $shaka = new Shaka(binary: $this->binary, level: $level);
        $shaka->setProbe(new class () implements Probe {
            public function read(string $path): Info
            {
                return new Info(
                    duration: 8.0,
                    hasVideo: true,
                    hasAudio: true,
                    width: 1280,
                    height: 720,
                    audioTracks: [['codec' => 'aac', 'language' => 'eng'], ['codec' => 'aac', 'language' => 'und']],
                    tracks: [
                        new Track(index: 0, type: Track::VIDEO, codec: 'h264'),
                        new Track(index: 1, type: Track::AUDIO, codec: 'aac', language: 'eng'),
                        new Track(index: 2, type: Track::AUDIO, codec: 'aac', language: 'und'),
                    ],
                );
            }

            public function valid(string $path): bool
            {
                return true;
            }

            public function getName(): string
            {
                return 'fake';
            }
        });

        return $shaka;
    }

    /**
     * @param  callable(Written): void|null  $segment  Listens for segments. Registered
     *                                                 after open(), which starts the job
     *                                                 and drops earlier listeners.
     */
    private function pack(Dash $output, ?Shaka $shaka = null, string $input = '720p.mp4', ?callable $segment = null): Package
    {
        $shaka = ($shaka ?? $this->shaka())->open($this->dir.'/'.$input, new Representation(1280, 720, 2538));

        if ($segment !== null) {
            $shaka->on(Shaka::SEGMENT, $segment);
        }

        return $shaka->output($output->segment(4))->pack($this->dir.'/out');
    }

    /**
     * @return array{argv: list<string>, flags: array<string, string|true>, streams: list<array<string, string>>, secret: array{content: string, mode: int}|null}
     */
    private function record(): array
    {
        $record = \json_decode((string) \file_get_contents($this->dir.'/out/.record.json'), true);
        $this->assertIsArray($record);

        /** @var array{argv: list<string>, flags: array<string, string|true>, streams: list<array<string, string>>, secret: array{content: string, mode: int}|null} $record */
        return $record;
    }

    private function protection(string $scheme): Protection
    {
        return new Protection($scheme, new Key(self::KID, self::VALUE, self::IV));
    }

    public function testIsNamedForTheFactory(): void
    {
        $this->assertSame('shaka', Adapter::packager('shaka')->getName());
    }

    public function testDescribesEachRungAndThenEachAudioTrack(): void
    {
        $this->pack(new Dash());

        $streams = $this->record()['streams'];

        $this->assertCount(3, $streams);
        $this->assertSame($this->dir.'/720p.mp4', $streams[0]['in']);
        $this->assertSame('video', $streams[0]['stream']);
        $this->assertSame($this->dir.'/out/stream_init_0.m4s', $streams[0]['init_segment']);
        $this->assertSame($this->dir.'/out/stream_chunk_0_$Number%05d$.m4s', $streams[0]['segment_template']);
        $this->assertSame('1', $streams[1]['stream']);
        $this->assertSame('2', $streams[2]['stream']);
        $this->assertSame($this->dir.'/out/stream_init_2.m4s', $streams[2]['init_segment']);
        $this->assertArrayNotHasKey('language', $streams[1], 'the language is read from the file');
    }

    public function testWritesAStaticManifestTheParserReadsBack(): void
    {
        $package = $this->pack(new Dash());
        $flags = $this->record()['flags'];

        $this->assertTrue($flags['generate_static_live_mpd']);
        $this->assertSame('4', $flags['segment_duration']);
        $this->assertSame($this->dir.'/out/manifest.mpd', $flags['mpd_output']);
        $this->assertCount(3, $package->variants());
        $this->assertCount(9, $package->segments());
        $this->assertNull($package->scheme());
        $this->assertFalse($package->encrypted());
    }

    public function testPutsTracksBackInTheOrderTheyWereDescribed(): void
    {
        $package = $this->pack(new Dash());

        $this->assertSame(['0', '1', '2'], \array_map(static fn (\Utopia\Video\Variant $variant): string => $variant->id, $package->variants()));
        $this->assertSame('stream_init_1.m4s', $package->variants()[1]->segments[0]->file);
    }

    public function testHandsTheKeyOverInAFileOnlyItCanRead(): void
    {
        $package = $this->pack((new Dash())->protect($this->protection(Protection::CBCS)));
        $record = $this->record();

        $this->assertStringNotContainsString(self::VALUE, \implode(' ', $record['argv']));
        $this->assertNotNull($record['secret']);
        $this->assertSame(0o600, $record['secret']['mode']);
        $this->assertSame(
            "--enable_raw_key_encryption\n--keys=label=:key_id=".self::KID.':key='.self::VALUE.':iv='.self::IV."\n",
            $record['secret']['content'],
        );
        $this->assertSame([], \glob($this->dir.'/out/.keys*') ?: [], 'the key file has to be gone once the run ends');
        $this->assertTrue($package->encrypted(self::KID));
    }

    public function testNeverHandsCencAnIv(): void
    {
        $this->pack((new Dash())->protect($this->protection(Protection::CENC)));

        $secret = $this->record()['secret'];
        $this->assertNotNull($secret);
        $this->assertStringNotContainsString(':iv=', $secret['content']);
    }

    public function testEncryptsFromTheFirstSampleAndSignalsEverySystem(): void
    {
        $this->pack((new Dash())->protect($this->protection(Protection::CBCS)));
        $flags = $this->record()['flags'];

        $this->assertSame('0', $flags['clear_lead']);
        $this->assertSame('cbcs', $flags['protection_scheme']);
        $this->assertSame('Widevine,PlayReady,FairPlay,CommonSystem', $flags['protection_systems']);
        $this->assertArrayNotHasKey('hls_key_uri', $flags, 'DASH has no FairPlay key URI');
    }

    public function testNamesTheFairPlayKeyInCmafPlaylists(): void
    {
        $this->pack((new Cmaf())->protect($this->protection(Protection::CBCS)));
        $record = $this->record();

        $this->assertSame('skd://'.self::KID, $record['flags']['hls_key_uri']);
        $this->assertSame($this->dir.'/out/master.m3u8', $record['flags']['hls_master_playlist_output']);
        $this->assertSame('stream_0.m3u8', $record['streams'][0]['playlist_name']);
        $this->assertSame('audio', $record['streams'][1]['hls_group_id']);
        $this->assertSame('eng', $record['streams'][1]['hls_name']);
        $this->assertSame('audio_2', $record['streams'][2]['hls_name']);
    }

    public function testReadsBackTheSignallingItWrote(): void
    {
        $package = $this->pack((new Dash())->protect($this->protection(Protection::CBCS)));

        $this->assertSame(Protection::CBCS, $package->scheme());
        $this->assertSame('UFJP', $package->system(Protection::PLAYREADY)?->header);
        $this->assertSame('V0lERVZJTkU=', $package->system(Protection::WIDEVINE)?->box);
    }

    public function testReportsSegmentsWhileItRuns(): void
    {
        $shipped = [];

        $package = $this->pack(new Dash(), segment: function (Written $written) use (&$shipped): void {
            $shipped[$written->file] = ($shipped[$written->file] ?? 0) + 1;
        });

        $this->assertCount(9, $shipped);
        $this->assertSame([1], \array_values(\array_unique($shipped)), 'nothing is reported twice');
        $this->assertArrayNotHasKey('.record.json', $shipped);
        $this->assertSame(\array_sum(\array_map(static fn (\Utopia\Video\Segment $segment): int => $segment->size, $package->segments())), $package->size());
    }

    public function testRemovesTheKeyFileWhenTheRunFails(): void
    {
        try {
            $this->pack((new Dash())->protect($this->protection(Protection::CENC)), input: 'broken.mp4');
            $this->fail('a failed run has to throw');
        } catch (Runtime $e) {
            $this->assertStringContainsString('broken', $e->output());
            $this->assertStringNotContainsString(self::VALUE, \implode(' ', $e->command()));
        }

        $this->assertSame([], \glob($this->dir.'/out/.keys*') ?: []);
    }

    public function testIsQuietUnlessAskedToSayMore(): void
    {
        $this->pack(new Dash());
        $this->assertTrue($this->record()['flags']['quiet']);

        $this->pack(new Dash(), $this->shaka(Adapter::INFO));
        $this->assertArrayNotHasKey('quiet', $this->record()['flags']);
    }

    public function testDropsTheManifestsWhenAskedTo(): void
    {
        $package = $this->pack((new Cmaf())->manifests(false));

        $this->assertSame([], $package->manifests());
        $this->assertFileDoesNotExist($this->dir.'/out/manifest.mpd');
        $this->assertFileDoesNotExist($this->dir.'/out/master.m3u8');
        $this->assertFileDoesNotExist($this->dir.'/out/stream_0.m3u8');
    }

    public function testKeepsBothDescriptionsOfACmafPackage(): void
    {
        $package = $this->pack(new Cmaf());

        $this->assertCount(5, $package->manifests());
        $this->assertSame('manifest.mpd', $package->manifests()[0]->file());
        $this->assertSame('master.m3u8', $package->manifests()[1]->file());
    }

    public function testRefusesHls(): void
    {
        $this->expectException(Unsupported::class);
        $this->expectExceptionMessage('MPEG-TS');

        $this->shaka()
            ->open($this->dir.'/720p.mp4', new Representation(1280, 720, 2538))
            ->output(new Hls())
            ->pack($this->dir.'/out');
    }

    public function testNeedsOneEncodedFilePerRung(): void
    {
        $this->expectException(Input::class);
        $this->expectExceptionMessage('one encoded file per representation');

        $this->shaka()
            ->open($this->dir.'/720p.mp4')
            ->add(new Representation(640, 360, 800), new Representation(1280, 720, 2538))
            ->output(new Dash())
            ->pack($this->dir.'/out');
    }

    public function testRefusesAPathThatWouldBreakItsDescriptor(): void
    {
        \mkdir($this->dir.'/a,b');

        $this->expectException(Input::class);
        $this->expectExceptionMessage('comma');

        $this->shaka()
            ->open($this->dir.'/720p.mp4', new Representation(1280, 720, 2538))
            ->output(new Dash())
            ->pack($this->dir.'/a,b');
    }

    public function testRefusesAMediaNameWithoutANumber(): void
    {
        $this->expectException(Input::class);
        $this->expectExceptionMessage('$Number$ or $Time$');

        $this->pack((new Dash())->media('chunk_$RepresentationID$.$ext$'));
    }

    public function testEndsTheJobWhateverHappens(): void
    {
        $shaka = $this->shaka();

        try {
            $this->pack(new Dash(), $shaka, 'broken.mp4');
        } catch (Runtime) {
        }

        $this->expectExceptionMessage('no source has been opened');

        $shaka->output(new Dash())->pack($this->dir.'/out');
    }

    public function testEndsTheJobWhenItRefusesToStart(): void
    {
        $shaka = $this->shaka();

        try {
            $shaka->open($this->dir.'/720p.mp4', new Representation(1280, 720, 2538))
                ->output(new Hls())
                ->pack($this->dir.'/out');
        } catch (Unsupported) {
        }

        $this->expectExceptionMessage('no source has been opened');

        $shaka->output(new Dash())->pack($this->dir.'/out');
    }
}

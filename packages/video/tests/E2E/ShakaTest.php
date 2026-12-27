<?php

declare(strict_types=1);

namespace Utopia\Video\Tests\E2E;

use Utopia\Video\Adapter\FFmpeg;
use Utopia\Video\Adapter\Shaka;
use Utopia\Video\Encoder;
use Utopia\Video\Key;
use Utopia\Video\Output\Cmaf;
use Utopia\Video\Output\Dash;
use Utopia\Video\Package;
use Utopia\Video\Packager;
use Utopia\Video\Process;
use Utopia\Video\Protection;
use Utopia\Video\Representation;
use Utopia\Video\Tests\Adapters;
use Utopia\Video\Tests\Boxes;
use Utopia\Video\Track;

/**
 * The adapter contract and the encryption Shaka is here for, against the real
 * binaries: ffmpeg encodes each rung, Shaka packages it.
 *
 * Encryption is proved from the outside. The boxes of what was written are
 * read back, and ffmpeg is asked to decode it with the key, which has to give
 * the very frames the clear package gives, and without it, which must not.
 */
final class ShakaTest extends Adapters
{
    private const string KID = '9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e';

    private const string VALUE = '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c';

    private const string IV = 'd58ce954203b7c9a9a9d467f59839249';

    protected function available(): bool
    {
        return Process::exists('ffmpeg') && Process::exists('ffprobe') && Process::exists('packager');
    }

    protected function encoder(): Encoder
    {
        return new Encoder();
    }

    protected function packager(): Packager
    {
        return new Packager(new Shaka());
    }

    protected function packaging(): \Utopia\Video\Output\Dash
    {
        return (new Dash())->segment(2);
    }

    protected function source(): string
    {
        $path = $this->dir.'/source.mp4';

        if (! \is_file($path)) {
            Process::run([
                'ffmpeg', '-y', '-hide_banner', '-loglevel', 'error',
                '-f', 'lavfi', '-i', 'testsrc=duration=6:size=640x480:rate=25',
                '-f', 'lavfi', '-i', 'sine=duration=6',
                '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p',
                '-force_key_frames', 'expr:gte(t,n_forced*2)',
                '-c:a', 'aac', '-shortest',
                $path,
            ], timeout: 120);
        }

        return $path;
    }

    protected function names(): array
    {
        return [
            'encoder' => 'ffmpeg',
            'packager' => 'shaka',
        ];
    }

    /**
     * A source with a picture and two dubs, each tagged with its language.
     */
    private function dubbed(): string
    {
        $path = $this->dir.'/dubbed.mp4';

        if (! \is_file($path)) {
            Process::run([
                'ffmpeg', '-y', '-hide_banner', '-loglevel', 'error',
                '-f', 'lavfi', '-i', 'testsrc=duration=6:size=640x360:rate=25',
                '-f', 'lavfi', '-i', 'sine=frequency=330:duration=6',
                '-f', 'lavfi', '-i', 'sine=frequency=990:duration=6',
                '-map', '0:v', '-map', '1:a', '-map', '2:a',
                '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p',
                '-force_key_frames', 'expr:gte(t,n_forced*2)',
                '-c:a', 'aac', '-metadata:s:a:0', 'language=eng', '-metadata:s:a:1', 'language=spa',
                $path,
            ], timeout: 120);
        }

        return $path;
    }

    /**
     * One rung, encoded once, so the clear and the protected package are cut
     * from exactly the same frames.
     */
    private function encoded(): string
    {
        $path = $this->dir.'/encoded.mp4';

        if (! \is_file($path)) {
            (new Encoder())
                ->open($this->dubbed())
                ->format($this->format())
                ->add(new Representation(640, 360, 600, 64))
                ->encode($path);
        }

        return $path;
    }

    private function key(): Key
    {
        return new Key(self::KID, self::VALUE, self::IV);
    }

    private function packed(Dash $output, string $dir): Package
    {
        return (new Shaka())
            ->open($this->encoded(), new Representation(640, 360, 600, 64))
            ->output($output->segment(2))
            ->pack($this->dir.'/'.$dir);
    }

    /**
     * The hash of every decoded video frame of the first two segments.
     *
     * @return list<string>
     */
    private function frames(Package $package, ?string $key = null): array
    {
        $video = $package->variants()[0];
        $this->assertSame(Track::VIDEO, $video->type);

        $joined = $this->dir.'/joined-'.\bin2hex(\random_bytes(4)).'.mp4';
        $bytes = '';

        foreach (\array_slice($video->segments, 0, 3) as $segment) {
            $bytes .= (string) \file_get_contents($segment->path);
        }

        \file_put_contents($joined, $bytes);

        $command = ['ffmpeg', '-hide_banner', '-loglevel', 'quiet'];

        if ($key !== null) {
            $command[] = '-decryption_key';
            $command[] = $key;
        }

        \array_push($command, '-i', $joined, '-map', '0:v', '-f', 'framemd5', '-');

        $hashes = [];

        foreach (\explode("\n", Process::read($command, 120)) as $line) {
            if ($line === '' || \str_starts_with($line, '#')) {
                continue;
            }

            $columns = \explode(',', $line);
            $hashes[] = \trim(\end($columns));
        }

        return $hashes;
    }

    /**
     * @return array{Package, Package}
     */
    private function both(Dash $clear, Dash $protected): array
    {
        return [$this->packed($clear, 'clear'), $this->packed($protected, 'protected')];
    }

    public function testEncryptsCmafWithCbcsSoOnlyTheKeyOpensIt(): void
    {
        [$clear, $protected] = $this->both(new Cmaf(), (new Cmaf())->protect(new Protection(Protection::CBCS, $this->key())));

        $this->assertTrue($protected->encrypted(self::KID));
        $this->assertSame(Protection::CBCS, $protected->scheme());

        $init = $protected->variants()[0]->segments[0];
        $this->assertTrue($init->init);
        $this->assertContains('encv', Boxes::types($init->path));
        $this->assertContains('pssh', Boxes::types($init->path));
        $this->assertSame('cbcs', Boxes::scheme($init->path));
        $this->assertSame(self::KID, Boxes::kid($init->path));

        $frames = $this->frames($clear);
        $this->assertNotEmpty($frames);
        $this->assertSame($frames, $this->frames($protected, self::VALUE));
    }

    public function testEncryptsDashWithCenc(): void
    {
        [$clear, $protected] = $this->both(new Dash(), (new Dash())->protect(new Protection(Protection::CENC, $this->key())));

        $init = $protected->variants()[0]->segments[0];
        $this->assertSame('cenc', Boxes::scheme($init->path));
        $this->assertSame($this->frames($clear), $this->frames($protected, self::VALUE));

        // Every audio track is encrypted under the same key.
        foreach (\array_slice($protected->variants(), 1) as $audio) {
            $this->assertSame(Track::AUDIO, $audio->type);
            $this->assertContains('enca', Boxes::types($audio->segments[0]->path));
            $this->assertSame(self::KID, Boxes::kid($audio->segments[0]->path));
        }
    }

    public function testAWrongKeyOpensNothing(): void
    {
        [$clear, $protected] = $this->both(new Dash(), (new Dash())->protect(new Protection(Protection::CENC, $this->key())));

        $this->assertNotSame($this->frames($clear), $this->frames($protected, \str_repeat('0', 32)));
    }

    /**
     * No clear lead: the first media segment is as encrypted as the rest.
     */
    public function testTheFirstSegmentIsAlreadyEncrypted(): void
    {
        $package = $this->packed((new Dash())->protect(new Protection(Protection::CENC, $this->key())), 'first');

        $first = $package->variants()[0]->segments[1];
        $this->assertFalse($first->init);
        $this->assertSame(1, $first->number);
        $this->assertContains('senc', Boxes::types($first->path));
    }

    public function testSignalsEverySystemInTheManifest(): void
    {
        $package = $this->packed((new Cmaf())->protect(new Protection(Protection::CBCS, $this->key())), 'signalled');

        $this->assertNotSame('', $package->system(Protection::WIDEVINE)?->box);
        $this->assertNotSame('', $package->system(Protection::PLAYREADY)?->box);
        $this->assertNotSame('', $package->system(Protection::PLAYREADY)?->header);
        $this->assertNotSame('', $package->system(Protection::CLEARKEY)?->box);
    }

    /**
     * Code that stores a package does not have to know which backend made it:
     * the same streams, in the same order, under the same kind of name.
     */
    public function testDescribesAPackageTheWayFFmpegDoes(): void
    {
        $describe = function (Package $package): array {
            return \array_map(static fn (\Utopia\Video\Variant $variant): array => [
                'type' => $variant->type,
                'spoken' => $variant->language !== null,
                'init' => $variant->segments[0]->file,
                'media' => $variant->segments[1]->file,
            ], $package->variants());
        };

        $shaka = (new Packager(new Shaka()))
            ->open($this->dubbed())
            ->format($this->format())
            ->add(new Representation(640, 360, 600, 64))
            ->output((new Dash())->segment(2))
            ->pack($this->dir.'/shaka');

        $ffmpeg = (new Packager(new FFmpeg()))
            ->open($this->dubbed())
            ->format($this->format())
            ->add(new Representation(640, 360, 600, 64))
            ->output((new Dash())->segment(2))
            ->pack($this->dir.'/ffmpeg');

        $this->assertSame($describe($ffmpeg), $describe($shaka));
        $this->assertCount(3, $shaka->variants());
        $this->assertCount(\count($ffmpeg->segments()), $shaka->segments());
    }
}

<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use Utopia\Video\Adapter\Mock;
use Utopia\Video\Encoder;
use Utopia\Video\Exception\Input;
use Utopia\Video\Key;
use Utopia\Video\Output\Cmaf;
use Utopia\Video\Packager;
use Utopia\Video\Protection;
use Utopia\Video\Pssh;
use Utopia\Video\Representation;

/**
 * The whole adapter contract, exercised without a single external tool.
 */
final class MockTest extends Adapters
{
    private Mock $adapter;

    protected function available(): bool
    {
        return true;
    }

    private function adapter(): Mock
    {
        return $this->adapter ??= new Mock();
    }

    protected function encoder(): Encoder
    {
        // Given as the probe as well, so nothing here reaches for a binary.
        return new Encoder($this->adapter(), $this->adapter());
    }

    protected function packager(): Packager
    {
        return new Packager($this->adapter(), probe: $this->adapter());
    }

    protected function source(): string
    {
        $path = $this->dir.'/source.mp4';

        if (! \is_file($path)) {
            \file_put_contents($path, 'pretend this is a video');
        }

        return $path;
    }

    protected function names(): array
    {
        return [
            'encoder' => 'mock',
            'packager' => 'mock',
        ];
    }

    /**
     * One class covering several capabilities is the point of the merge: pass it
     * once and it serves every role it can, on either facade.
     */
    public function testOneAdapterServesEveryCapabilityItImplements(): void
    {
        $mock = new Mock();

        $this->assertSame('mock', new Encoder($mock, $mock)->getName());
        $this->assertSame('mock', new Packager($mock, probe: $mock)->getName());
    }

    public function testDescribesTheSourceItWasToldToPretend(): void
    {
        $adapter = new Mock()->pretend(duration: 12.0, width: 1280, height: 720, audio: false);
        $info = new Encoder($adapter, $adapter)->probe($this->source());

        $this->assertEqualsWithDelta(12.0, $info->duration, PHP_FLOAT_EPSILON);
        $this->assertSame(1280, $info->width);
        $this->assertFalse($info->hasAudio);
    }

    /**
     * A double that accepts what the real backend refuses is worse than a plain
     * bug: it is what code gets proved against. FFmpeg raises Input for a source
     * with no picture in it, so this has to as well — it used to divide by zero.
     */
    /**
     * A presigned URL is a credential, and a refusal's message ends up in logs.
     */
    public function testARefusalNamesAUrlSourceWithoutItsSignature(): void
    {
        $mock = new Mock()->pretend(width: 0, height: 0);

        try {
            new Encoder($mock, $mock)->tile('https://bucket.example/v.mp4?X-Amz-Signature=secret', $this->dir);
            $this->fail('a source with no video was tiled');
        } catch (Input $e) {
            $this->assertStringContainsString('https://bucket.example/v.mp4', $e->getMessage());
            $this->assertStringNotContainsString('secret', $e->getMessage());
        }
    }

    public function testRefusesToTileASourceWithNoVideo(): void
    {
        $adapter = new Mock()->pretend(duration: 8.0, width: 0, height: 0, audio: true);

        $this->expectException(Input::class);
        $this->expectExceptionMessage('carries no video to tile');

        new Encoder($adapter, $adapter)->tile($this->source(), $this->dir.'/tiles');
    }

    public function testRefusesToGrabFromASourceWithNoPicture(): void
    {
        $adapter = new Mock()->pretend(duration: 8.0, width: 0, height: 0, audio: true);

        $this->expectException(Input::class);
        $this->expectExceptionMessage('carries no image to grab');

        new Encoder($adapter, $adapter)->grab($this->source(), $this->dir.'/still.jpg');
    }

    public function testWritesAPretendSubtitleStream(): void
    {
        $adapter = new Mock()->pretend(subtitles: 1);

        $path = new Encoder($adapter, $adapter)->subtitle($this->source(), 2, $this->dir.'/eng.vtt');

        $this->assertSame($this->dir.'/eng.vtt', $path);
        $this->assertStringStartsWith("WEBVTT\n", (string) \file_get_contents($path));
    }

    public function testRefusesToExtractAStreamThatIsNotASubtitle(): void
    {
        $this->expectException(Input::class);
        $this->expectExceptionMessage('no subtitle stream 0');

        $adapter = new Mock();

        new Encoder($adapter, $adapter)->subtitle($this->source(), 0, $this->dir.'/nothing.vtt');
    }

    public function testRefusesToTileASourceWithNoDuration(): void
    {
        $adapter = new Mock()->pretend(duration: 0.0);

        $this->expectException(Input::class);
        $this->expectExceptionMessage('no measurable duration');

        new Encoder($adapter, $adapter)->tile($this->source(), $this->dir.'/tiles');
    }

    /**
     * Code that handles protected packages can be proved without a packager
     * that really encrypts.
     */
    public function testDescribesAProtectedPackageAsEncryptedWithItsKey(): void
    {
        $key = Key::random(iv: true);

        $package = $this->packager()
            ->open($this->source())
            ->add(new Representation(320, 240, 400, 64))
            ->output(new Cmaf()->segment(2)->protect(new Protection(Protection::CBCS, $key)))
            ->pack($this->dir);

        $this->assertTrue($package->encrypted($key->id));
        $this->assertSame(Protection::CBCS, $package->scheme());
        $this->assertSame(
            [Protection::WIDEVINE, Protection::PLAYREADY, Protection::FAIRPLAY, Protection::CLEARKEY],
            \array_map(static fn (Pssh $pssh): string => $pssh->system, $package->pssh()),
        );
        $this->assertNotSame('', $package->system(Protection::PLAYREADY)?->header);
    }
}

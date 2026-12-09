<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\Attributes\TestDox;
use PHPUnit\Framework\TestCase;
use Utopia\Video\Format\Copy;
use Utopia\Video\Format\HEVC;
use Utopia\Video\Format\VP9;
use Utopia\Video\Format\X264;
use Utopia\Video\Output;

class FormatTest extends TestCase
{
    #[TestDox('X264 defaults to h264 with AAC audio')]
    public function testX264Defaults(): void
    {
        $args = (new X264())->build();

        $this->assertSame(['-c:v', 'libx264', '-c:a', 'aac'], \array_slice($args, 0, 4));
        $this->assertContains('-keyint_min', $args);
        $this->assertContains('-g', $args);
    }

    #[TestDox('The quality knobs reach the command')]
    public function testQualityKnobsAppear(): void
    {
        $args = (new X264())->crf(22)->bframes(3)->keyframe(2.0)->build();
        $argv = \implode(' ', $args);

        $this->assertStringContainsString('-crf 22', $argv);
        $this->assertStringContainsString('-bf 3', $argv);
        $this->assertStringContainsString('-force_key_frames expr:gte(t,n_forced*2)', $argv);
    }

    public function testFractionalKeyframeIntervalStaysReadable(): void
    {
        $args = (new X264())->keyframe(1.5)->build();

        $this->assertContains('expr:gte(t,n_forced*1.5)', $args);
    }

    /**
     * Packaging passes the segment length as the cadence to fall back on, since
     * a segment can only start where a keyframe already is. An encode to a plain
     * file has no segments and passes nothing.
     */
    public function testAFallbackCadenceIsUsedOnlyWhenNoneWasSet(): void
    {
        $this->assertContains('expr:gte(t,n_forced*6)', (new X264())->build(cadence: 6.0));
        $this->assertContains(
            'expr:gte(t,n_forced*2)',
            (new X264())->keyframe(2.0)->build(cadence: 6.0),
        );
        $this->assertNotContains('-force_key_frames', (new X264())->build());
    }

    public function testRawParametersAreAppendedLast(): void
    {
        $args = (new X264())->crf(22)->params(['-dn', '-sn'])->build();

        $this->assertSame(['-dn', '-sn'], \array_slice($args, -2));
    }

    public function testAudioOnlyJobDropsVideoArguments(): void
    {
        $args = (new X264())->crf(22)->bframes(3)->build(video: false);

        $this->assertSame(['-c:a', 'aac'], $args);
        $this->assertNotContains('-crf', $args);
        $this->assertNotContains('-c:v', $args);
    }

    public function testVideoOnlyJobDropsAudioCodec(): void
    {
        $args = (new X264())->build(audio: false);

        $this->assertNotContains('-c:a', $args);
        $this->assertContains('-c:v', $args);
    }

    #[TestDox('HEVC is tagged hvc1 so Apple players accept it')]
    public function testHevcTagsForApplePlayback(): void
    {
        $args = (new HEVC())->build();

        $this->assertContains('libx265', $args);
        $this->assertContains('hvc1', $args);
    }

    #[TestDox('VP9 can be packaged as DASH but not as HLS or CMAF')]
    public function testVp9PackagesAsDashOnly(): void
    {
        $format = new VP9();

        $this->assertSame([Output::DASH], $format->supports());
        $this->assertContains('libvpx-vp9', $format->build());
        $this->assertSame('libopus', $format->sound());
    }

    #[TestDox('X264 can be packaged as HLS, DASH and CMAF alike')]
    public function testX264PackagesEverywhere(): void
    {
        $this->assertSame(
            [Output::HLS, Output::DASH, Output::CMAF],
            (new X264())->supports(),
        );
    }

    public function testCopyIgnoresQualityKnobs(): void
    {
        $args = (new Copy())->crf(22)->bframes(3)->keyframe(2.0)->build();

        $this->assertSame(['-c:v', 'copy', '-c:a', 'copy'], $args);
    }

    public function testCodecsCanBeOverridden(): void
    {
        $format = new X264('h264_videotoolbox', 'libfdk_aac');

        $this->assertSame('h264_videotoolbox', $format->codec());
        $this->assertSame('libfdk_aac', $format->sound());
    }

    /**
     * codec() and build() have to agree, or a caller inspecting the format is
     * told one thing while ffmpeg is told another.
     */
    public function testCopyEmitsTheCodecsItReports(): void
    {
        $copy = new Copy();

        $this->assertSame('copy', $copy->codec());
        $this->assertSame(['-c:v', 'copy', '-c:a', 'copy'], $copy->build());

        $named = new Copy('libx264', 'libopus');

        $this->assertSame('libx264', $named->codec());
        $this->assertSame('libopus', $named->sound());
        $this->assertSame(['-c:v', 'libx264', '-c:a', 'libopus'], $named->build());
    }
}

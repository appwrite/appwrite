<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Video\Format\X264;
use Utopia\Video\Output\Cmaf;
use Utopia\Video\Output\Dash;
use Utopia\Video\Output\Hls;
use Utopia\Video\Thumb;
use Utopia\Video\Tile;

/**
 * Config objects are shared — across jobs, containers, and coroutines — so a
 * setter that touched its receiver would let one caller's settings bleed into
 * another's. Every setter has to return a modified copy instead.
 */
final class ImmutabilityTest extends TestCase
{
    /**
     * One row per setter: build a receiver, call the setter, and read the
     * value back off both objects. The closures are typed per class, which is
     * why the rows are declared with plain callable.
     *
     * @return \Iterator<string, array{callable, callable, callable, mixed, mixed}>
     */
    public static function setters(): \Iterator
    {
        yield 'Format::crf' => [
            fn (): \Utopia\Video\Format\X264 => new X264(),
            fn (X264 $it): \Utopia\Video\Format\X264 => $it->crf(18),
            fn (X264 $it): bool => \in_array('-crf', $it->build(), true),
            false,
            true,
        ];
        yield 'Format::bframes' => [
            fn (): \Utopia\Video\Format\X264 => new X264(),
            fn (X264 $it): \Utopia\Video\Format\X264 => $it->bframes(3),
            fn (X264 $it): bool => \in_array('-bf', $it->build(), true),
            false,
            true,
        ];
        yield 'Format::keyframe' => [
            fn (): \Utopia\Video\Format\X264 => new X264(),
            fn (X264 $it): \Utopia\Video\Format\X264 => $it->keyframe(2.0),
            fn (X264 $it): ?float => $it->interval(),
            null,
            2.0,
        ];
        yield 'Format::params' => [
            fn (): \Utopia\Video\Format\X264 => new X264(),
            fn (X264 $it): \Utopia\Video\Format\X264 => $it->params(['-movflags', '+faststart']),
            fn (X264 $it): bool => \in_array('-movflags', $it->build(), true),
            false,
            true,
        ];
        yield 'Output::segment' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->segment(2.0),
            fn (Hls $it): float => $it->duration(),
            6.0,
            2.0,
        ];
        yield 'Output::manifests' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->manifests(false),
            fn (Hls $it): bool => $it->keeps(),
            true,
            false,
        ];
        yield 'Output::name' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->name('ladder'),
            fn (Hls $it): string => $it->base(),
            'stream',
            'ladder',
        ];
        yield 'Output::params' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->params(['-max_muxing_queue_size', '1024']),
            fn (Hls $it): array => $it->extra(),
            [],
            ['-max_muxing_queue_size', '1024'],
        ];
        yield 'Hls::segments' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->segments(Hls::FMP4),
            fn (Hls $it): string => $it->container(),
            Hls::MPEGTS,
            Hls::FMP4,
        ];
        yield 'Hls::init' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->init('start.mp4'),
            fn (Hls $it): string => $it->initFile(),
            'init.mp4',
            'start.mp4',
        ];
        yield 'Hls::master' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->master('index.m3u8'),
            fn (Hls $it): string => $it->masterFile(),
            'master.m3u8',
            'index.m3u8',
        ];
        yield 'Hls::url' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->url('https://cdn.example/'),
            fn (Hls $it): string => $it->prefix(),
            '',
            'https://cdn.example/',
        ];
        yield 'Hls::flags' => [
            fn (): \Utopia\Video\Output\Hls => new Hls(),
            fn (Hls $it): \Utopia\Video\Output\Hls => $it->flags(['delete_segments']),
            fn (Hls $it): array => $it->hlsFlags(),
            ['independent_segments', 'temp_file'],
            ['delete_segments'],
        ];
        yield 'Dash::template' => [
            fn (): \Utopia\Video\Output\Dash => new Dash(),
            fn (Dash $it): \Utopia\Video\Output\Dash => $it->template(false),
            fn (Dash $it): bool => $it->templated(),
            true,
            false,
        ];
        yield 'Dash::timeline' => [
            fn (): \Utopia\Video\Output\Dash => new Dash(),
            fn (Dash $it): \Utopia\Video\Output\Dash => $it->timeline(false),
            fn (Dash $it): bool => $it->timelined(),
            true,
            false,
        ];
        yield 'Dash::manifest' => [
            fn (): \Utopia\Video\Output\Dash => new Dash(),
            fn (Dash $it): \Utopia\Video\Output\Dash => $it->manifest('video.mpd'),
            fn (Dash $it): string => $it->manifestFile(),
            'manifest.mpd',
            'video.mpd',
        ];
        yield 'Dash::init' => [
            fn (): \Utopia\Video\Output\Dash => new Dash(),
            fn (Dash $it): \Utopia\Video\Output\Dash => $it->init('i-$RepresentationID$.$ext$'),
            fn (Dash $it): string => $it->initPattern(),
            'stream_init_$RepresentationID$.$ext$',
            'i-$RepresentationID$.$ext$',
        ];
        yield 'Dash::media' => [
            fn (): \Utopia\Video\Output\Dash => new Dash(),
            fn (Dash $it): \Utopia\Video\Output\Dash => $it->media('m-$Number$.$ext$'),
            fn (Dash $it): string => $it->mediaPattern(),
            'stream_chunk_$RepresentationID$_$Number%05d$.$ext$',
            'm-$Number$.$ext$',
        ];
        yield 'Dash::sets' => [
            fn (): \Utopia\Video\Output\Dash => new Dash(),
            fn (Dash $it): \Utopia\Video\Output\Dash => $it->sets('id=0,streams=v'),
            fn (Dash $it): string => $it->adaptations(1, 1),
            'id=0,streams=v id=1,streams=a',
            'id=0,streams=v',
        ];
        yield 'Cmaf::master' => [
            fn (): \Utopia\Video\Output\Cmaf => new Cmaf(),
            fn (Cmaf $it): \Utopia\Video\Output\Cmaf => $it->master('index.m3u8'),
            fn (Cmaf $it): string => $it->masterFile(),
            'master.m3u8',
            'index.m3u8',
        ];
        yield 'Thumb::time' => [
            fn (): \Utopia\Video\Thumb => new Thumb(),
            fn (Thumb $it): \Utopia\Video\Thumb => $it->time(12.5),
            fn (Thumb $it): ?float => $it->at(),
            null,
            12.5,
        ];
        yield 'Thumb::width' => [
            fn (): \Utopia\Video\Thumb => new Thumb(),
            fn (Thumb $it): \Utopia\Video\Thumb => $it->width(640),
            fn (Thumb $it): int => $it->size(),
            320,
            640,
        ];
        yield 'Thumb::quality' => [
            fn (): \Utopia\Video\Thumb => new Thumb(),
            fn (Thumb $it): \Utopia\Video\Thumb => $it->quality(4),
            fn (Thumb $it): int => $it->scale(),
            2,
            4,
        ];
        yield 'Tile::interval' => [
            fn (): \Utopia\Video\Tile => new Tile(),
            fn (Tile $it): \Utopia\Video\Tile => $it->interval(5.0),
            fn (Tile $it): float => $it->every(30.0),
            2.0,
            5.0,
        ];
        yield 'Tile::width' => [
            fn (): \Utopia\Video\Tile => new Tile(),
            fn (Tile $it): \Utopia\Video\Tile => $it->width(200),
            fn (Tile $it): int => $it->size(),
            160,
            200,
        ];
        yield 'Tile::grid' => [
            fn (): \Utopia\Video\Tile => new Tile(),
            fn (Tile $it): \Utopia\Video\Tile => $it->grid(4, 3),
            fn (Tile $it): int => $it->cells(),
            25,
            12,
        ];
        yield 'Tile::quality' => [
            fn (): \Utopia\Video\Tile => new Tile(),
            fn (Tile $it): \Utopia\Video\Tile => $it->quality(5),
            fn (Tile $it): int => $it->scale(),
            3,
            5,
        ];
        yield 'Tile::name' => [
            fn (): \Utopia\Video\Tile => new Tile(),
            fn (Tile $it): \Utopia\Video\Tile => $it->name('thumbs'),
            fn (Tile $it): string => $it->base(),
            'sprite',
            'thumbs',
        ];
        yield 'Tile::vtt' => [
            fn (): \Utopia\Video\Tile => new Tile(),
            fn (Tile $it): \Utopia\Video\Tile => $it->vtt(false),
            fn (Tile $it): bool => $it->writes(),
            true,
            false,
        ];
    }

    #[DataProvider('setters')]
    public function testASetterReturnsACopyAndLeavesItsReceiverAlone(
        callable $make,
        callable $set,
        callable $read,
        mixed $default,
        mixed $changed,
    ): void {
        $original = $make();
        $modified = $set($original);

        $this->assertNotSame($original, $modified, 'a setter has to return a new instance');
        $this->assertSame($default, $read($original), 'the receiver must keep its value');
        $this->assertSame($changed, $read($modified), 'the copy must carry the new value');
    }

    /**
     * A chain accumulates across copies: each call starts from the last copy,
     * so the end of the chain carries everything set along the way.
     */
    public function testAChainAccumulatesAcrossCopies(): void
    {
        $format = new X264()->crf(22)->bframes(3);
        $args = $format->build();

        $this->assertContains('-crf', $args);
        $this->assertContains('-bf', $args);
    }

    /**
     * The sharing scenario itself: two jobs configure one shared preset and
     * neither sees the other's settings.
     */
    public function testTwoHoldersOfOneInstanceCannotAffectEachOther(): void
    {
        $shared = new X264();

        $first = $shared->crf(18);
        $second = $shared->crf(30);

        $this->assertContains('18', $first->build());
        $this->assertContains('30', $second->build());
        $this->assertNotContains('-crf', $shared->build());
    }
}

<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Videos;

use Appwrite\Platform\Modules\Videos\Base;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\HLS\Manifest\Get;
use PHPUnit\Framework\MockObject\MockObject;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

/**
 * A manifest is built from the lists its video or rendition already carries.
 * The database is only asked when a document came back without its list.
 */
final class ManifestListsTest extends TestCase
{
    public function testVideoListsAreUsedWithoutAQuery(): void
    {
        $db = $this->database();
        $db->expects($this->never())->method('find');
        $db->expects($this->never())->method('count');

        $video = new Document([
            '$id' => 'video1',
            '$sequence' => '7',
            'renditions' => [
                $this->row('hls-low', ['output' => Base::OUTPUT_HLS, 'codec' => Base::CODEC_H264, 'status' => Base::STATUS_READY, 'height' => 360, 'width' => 640, 'videoBitRate' => 800]),
                $this->row('dash-low', ['output' => Base::OUTPUT_DASH, 'codec' => Base::CODEC_H264, 'status' => Base::STATUS_READY, 'height' => 360, 'width' => 640, 'videoBitRate' => 800]),
                $this->row('hls-high', ['output' => Base::OUTPUT_HLS, 'codec' => Base::CODEC_H264, 'status' => Base::STATUS_READY, 'height' => 720, 'width' => 1280, 'videoBitRate' => 2500]),
                $this->row('hls-pending', ['output' => Base::OUTPUT_HLS, 'codec' => Base::CODEC_H264, 'status' => Base::STATUS_PENDING, 'height' => 480, 'width' => 854, 'videoBitRate' => 1200]),
            ],
            'captions' => [
                $this->row('ready', ['status' => Base::STATUS_READY]),
                $this->row('pending', ['status' => Base::STATUS_PENDING]),
            ],
        ]);

        $manifest = $this->manifest();

        $this->assertSame(
            ['hls-low', 'hls-high'],
            $this->ids($manifest->renditions($db, new Authorization(), $video, Base::OUTPUT_HLS))
        );
        $this->assertSame(['ready'], $this->ids($manifest->captions($db, new Authorization(), $video)));
    }

    /**
     * Cached lists can arrive in create order; the master still lists the
     * lowest resolution first so a player can open on the cheapest rung.
     */
    public function testReadyRenditionsAreLowestHeightFirst(): void
    {
        $db = $this->database();
        $db->expects($this->never())->method('find');

        $video = new Document([
            '$id' => 'video1',
            '$sequence' => '7',
            'renditions' => [
                $this->row('hls-720', [
                    'output' => Base::OUTPUT_HLS,
                    'codec' => Base::CODEC_H264,
                    'status' => Base::STATUS_READY,
                    'height' => 720,
                    'width' => 1280,
                    'videoBitRate' => 2500,
                ]),
                $this->row('hls-360', [
                    'output' => Base::OUTPUT_HLS,
                    'codec' => Base::CODEC_H264,
                    'status' => Base::STATUS_READY,
                    'height' => 360,
                    'width' => 640,
                    'videoBitRate' => 800,
                ]),
                $this->row('hls-1080', [
                    'output' => Base::OUTPUT_HLS,
                    'codec' => Base::CODEC_H264,
                    'status' => Base::STATUS_READY,
                    'height' => 1080,
                    'width' => 1920,
                    'videoBitRate' => 5000,
                ]),
            ],
        ]);

        $this->assertSame(
            ['hls-360', 'hls-720', 'hls-1080'],
            $this->ids($this->manifest()->renditions($db, new Authorization(), $video, Base::OUTPUT_HLS))
        );
    }

    public function testRenditionListIsUsedWithoutAQuery(): void
    {
        $db = $this->database();
        $db->expects($this->never())->method('find');
        $db->expects($this->never())->method('count');

        $rendition = new Document([
            '$id' => 'rendition1',
            '$sequence' => '9',
            'segments' => [
                $this->row('video-init', ['streamId' => 0]),
                $this->row('audio-init', ['streamId' => 1]),
                $this->row('video-1', ['streamId' => 0]),
                $this->row('audio-1', ['streamId' => 1]),
            ],
        ]);

        $this->assertSame(
            ['audio-init', 'audio-1'],
            $this->ids($this->manifest()->segments($db, new Authorization(), $rendition, 1))
        );
    }

    public function testDocumentsWithoutListsAreQueried(): void
    {
        $asked = [];
        $db = $this->database();
        $db->method('count')->willReturn(1);
        $db->method('find')->willReturnCallback(function (string $collection) use (&$asked): array {
            $asked[] = $collection;

            return [$this->row('from-' . $collection, ['codec' => Base::CODEC_H264, 'status' => Base::STATUS_READY])];
        });

        $video = new Document(['$id' => 'video1', '$sequence' => '7']);
        $rendition = new Document(['$id' => 'rendition1', '$sequence' => '9']);
        $manifest = $this->manifest();

        $manifest->renditions($db, new Authorization(), $video, Base::OUTPUT_HLS);
        $manifest->captions($db, new Authorization(), $video);
        $manifest->segments($db, new Authorization(), $rendition, 0);

        $this->assertSame(['videosRenditions', 'videosCaptions', 'videosRenditionsSegments'], $asked);
    }

    private function database(): Database&MockObject
    {
        $db = $this->createMock(Database::class);
        $db->method('skipFilters')->willReturnCallback(static fn (callable $callback): mixed => $callback());

        return $db;
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function row(string $id, array $attributes): Document
    {
        return new Document(['$id' => $id, ...$attributes]);
    }

    /**
     * @param array<Document> $documents
     * @return array<string>
     */
    private function ids(array $documents): array
    {
        return \array_map(fn (Document $document) => $document->getId(), $documents);
    }

    /**
     * The master manifest action, with the three list readers callable.
     */
    private function manifest(): object
    {
        return new class () extends Get {
            /** @return array<Document> */
            public function renditions(Database $db, Authorization $authorization, Document $video, string $output): array
            {
                return $this->getReadyRenditions($db, $authorization, $video, $output);
            }

            /** @return array<Document> */
            public function captions(Database $db, Authorization $authorization, Document $video): array
            {
                return $this->getReadyCaptions($db, $authorization, $video);
            }

            /** @return array<Document> */
            public function segments(Database $db, Authorization $authorization, Document $rendition, int $streamId): array
            {
                return $this->getStreamSegments($db, $authorization, $rendition, $streamId);
            }
        };
    }
}

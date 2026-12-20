<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Videos;

use Appwrite\Platform\Modules\Videos\Base;
use Appwrite\Utopia\Request;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\MockObject\MockObject;
use PHPUnit\Framework\TestCase;
use Swoole\Http\Request as SwooleRequest;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

final class BaseTest extends TestCase
{
    protected function setUp(): void
    {
        Config::setParam('videos-codecs', \json_decode((string) \file_get_contents(\dirname(__DIR__, 5) . '/app/config/videos-codecs.json'), true, 512, JSON_THROW_ON_ERROR));

        if (!\defined('APP_STORAGE_VIDEOS_TMP')) {
            \define('APP_STORAGE_VIDEOS_TMP', \sys_get_temp_dir() . '/appwrite-videos-tmp-' . \uniqid('', true));
        }
    }

    #[DataProvider('codecOutputMatrix')]
    public function testCodecSupportsOutput(string $codec, string $output, bool $expected): void
    {
        $this->assertSame($expected, Base::codecSupportsOutput($codec, $output));
    }

    /**
     * @return \Iterator<string, array{string, string, bool}>
     */
    public static function codecOutputMatrix(): \Iterator
    {
        yield 'h264 hls' => [Base::CODEC_H264, Base::OUTPUT_HLS, true];
        yield 'h264 dash' => [Base::CODEC_H264, Base::OUTPUT_DASH, true];
        yield 'h264 cmaf' => [Base::CODEC_H264, Base::OUTPUT_CMAF, true];
        yield 'hevc hls' => [Base::CODEC_HEVC, Base::OUTPUT_HLS, true];
        yield 'hevc dash' => [Base::CODEC_HEVC, Base::OUTPUT_DASH, true];
        yield 'hevc cmaf' => [Base::CODEC_HEVC, Base::OUTPUT_CMAF, true];
        yield 'vp9 dash' => [Base::CODEC_VP9, Base::OUTPUT_DASH, true];
        yield 'vp9 hls' => [Base::CODEC_VP9, Base::OUTPUT_HLS, false];
        yield 'vp9 cmaf' => [Base::CODEC_VP9, Base::OUTPUT_CMAF, false];
        yield 'unknown codec' => ['av1', Base::OUTPUT_HLS, false];
        yield 'unknown output' => [Base::CODEC_H264, 'mkv', false];
    }

    #[DataProvider('encryptionMatrix')]
    public function testEncryptionFollowsTheOutput(string $output, string $expected): void
    {
        $this->assertSame($expected, Base::encryption($output));
    }

    /**
     * DASH reaches no Apple device, so it takes cenc, which every DASH player
     * reads; CMAF is played by HLS too, so it takes cbcs, the one scheme
     * FairPlay decrypts; HLS segments are MPEG-TS and are never encrypted.
     *
     * @return \Iterator<string, array{string, string}>
     */
    public static function encryptionMatrix(): \Iterator
    {
        yield 'dash' => [Base::OUTPUT_DASH, 'cenc'];
        yield 'cmaf' => [Base::OUTPUT_CMAF, 'cbcs'];
        yield 'hls' => [Base::OUTPUT_HLS, ''];
        yield 'unknown output' => ['mkv', ''];
    }

    public function testEnabledCodecsOmitsDisabled(): void
    {
        $this->assertSame([Base::CODEC_H264], Base::enabledCodecs());
        $this->assertEqualsCanonicalizing(
            [Base::CODEC_H264, Base::CODEC_HEVC, Base::CODEC_VP9],
            Base::codecIds()
        );
    }

    public function testNormalizeCodecDefaultsEmptyToH264(): void
    {
        $this->assertSame(Base::CODEC_H264, Base::normalizeCodec(null));
        $this->assertSame(Base::CODEC_H264, Base::normalizeCodec(''));
        $this->assertSame(Base::CODEC_HEVC, Base::normalizeCodec('HEVC'));
    }

    public function testTmpJobPathShape(): void
    {
        $path = Base::tmpJobPath('proj1', 'vid1', Base::JOB_RENDITION, 'ren1');
        $name = \basename($path);

        $this->assertSame(Base::tmpJobsRoot() . '/' . $name, $path);
        $this->assertSame(12, \strpos($name, '~'));
        $this->assertTrue(\ctype_digit(\substr($name, 0, 12)));
        $this->assertStringEndsWith('~proj1~vid1~rendition-ren1', $name);
    }

    public function testJobMatchesProjectAndVideo(): void
    {
        $name = '202610121200~proj1~vid1~rendition-ren1';

        $this->assertTrue(Base::jobMatches($name, 'proj1', 'vid1'));
        $this->assertTrue(Base::jobMatches($name, 'proj1'));
        $this->assertFalse(Base::jobMatches($name, 'proj1', 'vid2'));
        $this->assertFalse(Base::jobMatches($name, 'proj1', 'vid'));
        $this->assertFalse(Base::jobMatches($name, 'proj', 'vid1'));
        $this->assertFalse(Base::jobMatches($name, 'proj10'));
        $this->assertFalse(Base::jobMatches('202610121200~proj10~vid1~rendition-ren1', 'proj1', 'vid1'));
        $this->assertFalse(Base::jobMatches('not-a-stamp', 'proj1', 'vid1'));
        $this->assertFalse(Base::jobMatches('2026101212xx~proj1~vid1~rendition-ren1', 'proj1', 'vid1'));
        $this->assertFalse(Base::jobMatches('202610121200', 'proj1'));
        $this->assertFalse(Base::jobMatches($name, ''));
    }

    public function testJobMatchesRenditionSuffix(): void
    {
        $name = '202610121200~proj1~vid1~rendition-ren1';
        $neighbor = '202610121200~proj1~vid1~rendition-ren2';
        $caption = '202610121200~proj1~vid1~caption-cap1';

        $this->assertTrue(Base::jobMatches($name, 'proj1', 'vid1', 'rendition-ren1'));
        $this->assertFalse(Base::jobMatches($name, 'proj1', 'vid1', 'rendition-ren2'));
        $this->assertFalse(Base::jobMatches($name, 'proj1', 'vid1', 'rendition-ren'));
        $this->assertFalse(Base::jobMatches($neighbor, 'proj1', 'vid1', 'rendition-ren1'));
        $this->assertFalse(Base::jobMatches($caption, 'proj1', 'vid1', 'rendition-ren1'));
        $this->assertFalse(Base::jobMatches($name, 'proj1', '', 'rendition-ren1'));
        $this->assertTrue(Base::jobMatches($neighbor, 'proj1', 'vid1'));
    }

    public function testWithProjectAppendsUpdatedAt(): void
    {
        $base = new class () extends Base {
            public function expose(string $uri, Request $request, \Utopia\Database\Document $video): string
            {
                return $this->withProject($uri, $request, $video);
            }

            public function exposePublic(\Utopia\Database\Document $video): bool
            {
                return $this->isPublicRead($video);
            }
        };

        $swoole = new SwooleRequest();
        $swoole->get = ['project' => 'proj1'];
        $request = new Request($swoole);
        $video = new \Utopia\Database\Document([
            '$id' => 'vid1',
            '$updatedAt' => '2026-01-02T03:04:05.000+00:00',
            '$permissions' => ['read("any")'],
        ]);

        $this->assertSame(
            '/v1/videos/vid1/outputs/hls/master.m3u8?project=proj1&updatedAt=2026-01-02T03%3A04%3A05.000%2B00%3A00',
            $base->expose('/v1/videos/vid1/outputs/hls/master.m3u8', $request, $video)
        );

        $swoole = new SwooleRequest();
        $swoole->get = ['project' => 'proj1', 'environment' => 'env1'];
        $swoole->header = ['x-appwrite-impersonate-user-id' => 'user1'];
        $this->assertSame(
            '/v1/videos/vid1/outputs/hls/master.m3u8?project=proj1&environment=env1&impersonateuserid=user1&updatedAt=2026-01-02T03%3A04%3A05.000%2B00%3A00',
            $base->expose('/v1/videos/vid1/outputs/hls/master.m3u8', new Request($swoole), $video)
        );
        $this->assertTrue($base->exposePublic($video));
        $this->assertFalse($base->exposePublic(new \Utopia\Database\Document([
            '$permissions' => ['read("user:abc")'],
        ])));
        $this->assertSame('video-proj1-vid1', Base::videoSurrogateKey('proj1', 'vid1'));
        $this->assertSame('video-proj1-vid1', Base::videoSurrogateKey('Proj1', 'Vid1'));
    }

    /**
     * A row last updated at 01:00 is older than a 14:00 cutoff on the same day.
     * The row's date and the cutoff are written in different formats, and as
     * strings the row would look newer.
     */
    public function testRowOlderThanACutoffOnTheSameDayIsWritten(): void
    {
        $db = $this->lockedRow('2026-11-29T01:00:00.000+00:00');
        $db->expects($this->once())->method('updateDocument')->willReturn(new Document(['$id' => 'row1']));
        $db->expects($this->once())->method('deleteDocument')->willReturn(true);

        $queries = [
            Query::equal('status', [Base::STATUS_STARTED]),
            Query::lessThanEqual('$updatedAt', '2026-11-29 14:00:00.000'),
        ];

        $this->assertInstanceOf(Document::class, Base::updateDocumentIf($db, 'videosRenditions', 'row1', $queries, new Document(['status' => Base::STATUS_ABORTED])));
        $this->assertTrue(Base::deleteDocumentIf($db, 'videosRenditions', 'row1', $queries));
    }

    public function testRowNewerThanTheCutoffIsLeftAlone(): void
    {
        $db = $this->lockedRow('2026-11-29T15:00:00.000+00:00');
        $db->expects($this->never())->method('updateDocument');
        $db->expects($this->never())->method('deleteDocument');

        $queries = [
            Query::equal('status', [Base::STATUS_STARTED]),
            Query::lessThanEqual('$updatedAt', '2026-11-29 14:00:00.000'),
        ];

        $this->assertNull(Base::updateDocumentIf($db, 'videosRenditions', 'row1', $queries, new Document(['status' => Base::STATUS_ABORTED])));
        $this->assertFalse(Base::deleteDocumentIf($db, 'videosRenditions', 'row1', $queries));
    }

    /**
     * A database holding one started row, last updated at the given time.
     */
    private function lockedRow(string $updatedAt): Database&MockObject
    {
        $db = $this->createMock(Database::class);
        $db->method('skipFilters')->willReturnCallback(static fn (callable $callback): mixed => $callback());
        $db->method('withTransaction')->willReturnCallback(static fn (callable $callback): mixed => $callback());
        $db->method('getDocument')->willReturn(new Document([
            '$id' => 'row1',
            '$updatedAt' => $updatedAt,
            'status' => Base::STATUS_STARTED,
        ]));

        return $db;
    }
}

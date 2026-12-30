<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Videos;

use Appwrite\Platform\Modules\Videos\Base;
use PHPUnit\Framework\MockObject\MockObject;
use PHPUnit\Framework\TestCase;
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

    /**
     * A row last updated at 01:00 is older than a 14:00 cutoff on the same day.
     * The row's date and the cutoff are written in different formats, and as
     * strings the row would look newer.
     */
    public function testRowOlderThanACutoffOnTheSameDayIsWritten(): void
    {
        $db = $this->lockedRow('2026-11-29T01:00:00.000+00:00');
        $db->expects($this->once())->method('updateDocument')->willReturn(new Document(['$id' => 'row1']));

        $queries = [
            Query::equal('status', [Base::STATUS_STARTED]),
            Query::lessThanEqual('$updatedAt', '2026-11-29 14:00:00.000'),
        ];

        $this->assertInstanceOf(Document::class, Base::updateDocumentIf($db, 'videosRenditions', 'row1', $queries, new Document(['status' => Base::STATUS_ABORTED])));
    }

    public function testRowNewerThanTheCutoffIsLeftAlone(): void
    {
        $db = $this->lockedRow('2026-11-29T15:00:00.000+00:00');
        $db->expects($this->never())->method('updateDocument');

        $queries = [
            Query::equal('status', [Base::STATUS_STARTED]),
            Query::lessThanEqual('$updatedAt', '2026-11-29 14:00:00.000'),
        ];

        $this->assertNull(Base::updateDocumentIf($db, 'videosRenditions', 'row1', $queries, new Document(['status' => Base::STATUS_ABORTED])));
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

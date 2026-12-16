<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\CollectionKind;
use Appwrite\Database\Migration\Sequence;
use Iterator;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;

#[Group('relocation')]
final class CollectionKindTest extends TestCase
{
    private const array SYSTEM = ['audit', 'users', 'databases', 'buckets'];

    private const string DATABASE = '01936f4e-7b2a-7c3d-8e4f-5a6b7c8d9e0f';

    private const string TABLE = '01936f4e-7b2b-7c3d-8e4f-5a6b7c8d9e10';

    /**
     * @return Iterator<string, array{string, CollectionKind}>
     */
    public static function ids(): Iterator
    {
        yield 'system collection' => ['users', CollectionKind::System];
        yield 'audit is a system collection' => ['audit', CollectionKind::System];
        yield 'abuse is retired' => ['abuse', CollectionKind::Retired];
        yield 'builds is retired' => ['builds', CollectionKind::Retired];
        yield 'stats is retired' => ['stats', CollectionKind::Retired];
        yield 'executions is retired' => ['executions', CollectionKind::Retired];
        yield 'table rows' => ['database_3_collection_17', CollectionKind::Collection];
        yield 'database metadata' => ['database_3', CollectionKind::Database];
        yield 'bucket files' => ['bucket_9', CollectionKind::Bucket];
        yield 'junction' => ['_12_40', CollectionKind::Junction];
        yield 'uuid table rows' => ['database_' . self::DATABASE . '_collection_' . self::TABLE, CollectionKind::Collection];
        yield 'uuid database metadata' => ['database_' . self::DATABASE, CollectionKind::Database];
        yield 'uuid bucket files' => ['bucket_' . self::DATABASE, CollectionKind::Bucket];
        yield 'uuid junction' => ['_' . self::DATABASE . '_' . self::TABLE, CollectionKind::Junction];
        yield 'uppercase uuid' => ['database_' . \strtoupper(self::DATABASE), CollectionKind::Legacy];
        yield 'truncated uuid' => ['database_01936f4e-7b2a-7c3d-8e4f', CollectionKind::Legacy];
        yield 'key-named table' => ['database_3_collection_orders', CollectionKind::Legacy];
        yield 'key-named database' => ['database_main', CollectionKind::Legacy];
        yield 'key-named bucket' => ['bucket_avatars', CollectionKind::Legacy];
        yield 'zero sequence junction' => ['_0_4', CollectionKind::Legacy];
        yield 'zero-padded sequence' => ['database_03', CollectionKind::Legacy];
        yield 'single sequence junction' => ['_12', CollectionKind::Legacy];
        yield 'triple sequence junction' => ['_1_2_3', CollectionKind::Legacy];
        yield 'trailing suffix' => ['database_3_collection_17_backup', CollectionKind::Legacy];
        yield 'unknown collection' => ['orders', CollectionKind::Legacy];
    }

    #[DataProvider('ids')]
    public function testClassifiesTheCollectionIdByItsShape(string $id, CollectionKind $expected): void
    {
        $this->assertSame($expected, CollectionKind::of($id, self::SYSTEM));
    }

    public function testSystemMembershipWinsOverTheSequenceShape(): void
    {
        $this->assertSame(CollectionKind::System, CollectionKind::of('database_1', ['database_1']));
    }

    public function testARetiredCollectionStaysRetiredWhenListedAsSystem(): void
    {
        $this->assertSame(CollectionKind::Retired, CollectionKind::of('stats', ['stats']));
    }

    public function testAuditIsLegacyWhenNotInTheSystemSet(): void
    {
        $this->assertSame(CollectionKind::Legacy, CollectionKind::of('audit', ['users']));
    }

    /**
     * @return Iterator<string, array{string, list<string>}>
     */
    public static function sequences(): Iterator
    {
        yield 'database metadata' => ['database_3', ['3']];
        yield 'table rows' => ['database_3_collection_17', ['3', '17']];
        yield 'bucket files' => ['bucket_9', ['9']];
        yield 'junction' => ['_12_40', ['12', '40']];
        yield 'uuid table rows' => ['database_' . self::DATABASE . '_collection_' . self::TABLE, [self::DATABASE, self::TABLE]];
        yield 'uuid junction' => ['_' . self::DATABASE . '_' . self::TABLE, [self::DATABASE, self::TABLE]];
        yield 'system collection' => ['users', []];
        yield 'key-named table' => ['database_3_collection_orders', []];
        yield 'zero sequence junction' => ['_0_4', []];
    }

    /**
     * @param list<string> $expected
     */
    #[DataProvider('sequences')]
    public function testListsTheSequencesTheIdEmbedsInOrder(string $id, array $expected): void
    {
        $this->assertSame($expected, CollectionKind::sequences($id));
    }

    public function testASequenceIsOnlyAWholeIntegerOrUuid(): void
    {
        $this->assertTrue(Sequence::isValid('42'));
        $this->assertTrue(Sequence::isValid(self::DATABASE));
        $this->assertFalse(Sequence::isValid('0'));
        $this->assertFalse(Sequence::isValid('042'));
        $this->assertFalse(Sequence::isValid('4_2'));
        $this->assertFalse(Sequence::isValid(''));
        $this->assertFalse(Sequence::isValid(\strtoupper(self::DATABASE)));
        $this->assertFalse(Sequence::isValid(\substr(self::DATABASE, 1)));
    }
}

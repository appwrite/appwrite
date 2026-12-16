<?php

declare(strict_types=1);

namespace Tests\Unit\Deletes;

use Appwrite\Database\Factory;
use Appwrite\Deletes\Collections;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Tests\Unit\Database\Migration\Fixture;
use Utopia\Audit\Adapter\Database as AuditDatabase;
use Utopia\Audit\Audit;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Two projects on one host's shared tables, as the deletes worker finds them. The audit
 * collection's `_metadata` row is tenantless, so either project's handle can delete it:
 * deleting one project must keep that row and remove only its own audit rows.
 */
final class CollectionsTest extends TestCase
{
    private const string OWNED = 'database_1_collection_1';

    private Fixture $fixture;

    private Database $deleted;

    private Database $kept;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();
        $this->fixture->shared();

        $factory = new Factory($this->fixture->pools, $this->fixture->cache, $this->fixture->authorization);
        $this->deleted = $factory->project($this->project('1'));
        $this->kept = $factory->project($this->project('2'));
    }

    public function testCleaningAProjectKeepsTheAuditCollectionOfEveryOtherProject(): void
    {
        $this->audit($this->deleted);
        $this->audit($this->kept);

        $this->clean($this->deleted);

        $this->assertInstanceOf(Collection::class, $this->collection($this->kept, 'audit'), 'The audit collection every project shares must keep its definition');
        $this->assertCount(1, $this->fixture->find($this->kept, 'audit'), 'The other project must keep its audit rows');
        $this->assertSame([], $this->fixture->find($this->deleted, 'audit'), 'The deleted project must lose its audit rows');
    }

    public function testCleaningAProjectDropsTheCollectionsItOwns(): void
    {
        $deleted = $this->deleted;
        $this->fixture->authorization->skip(static fn (): Collection => $deleted->createCollection(Collection::create(
            id: self::OWNED,
            attributes: [Attribute::string(key: 'title', size: 64)],
        )));
        $this->assertInstanceOf(Collection::class, $this->collection($this->deleted, self::OWNED));

        $this->clean($this->deleted);

        $this->assertNull($this->collection($this->deleted, self::OWNED), 'A collection the deleted project owns must be dropped');
    }

    public function testCleaningDeletesADefinitionTheDropLeftBehind(): void
    {
        $factory = new RetainingFactory($this->fixture->pools, $this->fixture->cache, $this->fixture->authorization);
        $deleted = $factory->project($this->project('1'));
        $this->fixture->authorization->skip(static fn (): Collection => $deleted->createCollection(Collection::create(
            id: self::OWNED,
            attributes: [Attribute::string(key: 'title', size: 64)],
        )));

        $this->clean($deleted);

        $this->assertFalse($deleted->collectionExists(self::OWNED), 'The owned collection\'s table must be dropped');
        $this->assertNull($this->collection($deleted, self::OWNED), 'A definition the drop kept must be deleted');
    }

    public function testCleaningRefusesAHandleScopedToAnotherProject(): void
    {
        $this->audit($this->kept);
        $collections = new Collections((string) $this->deleted->getTenant());
        $kept = $this->kept;

        try {
            $this->fixture->authorization->skip(static fn () => $collections->clean($kept));
            $this->fail('Cleaning through another project\'s handle must be refused');
        } catch (RuntimeException) {
        }

        $this->assertCount(1, $this->fixture->find($this->kept, 'audit'), 'A refused clean must leave the other project untouched');
    }

    private function project(string $sequence): Document
    {
        return new Document([
            '$id' => 'project-' . $sequence,
            '$sequence' => $sequence,
            'database' => Factory::SCHEME . '://' . Fixture::MAIN . '?database=' . APP_DATABASE . '&namespace=' . Fixture::NAMESPACE,
        ]);
    }

    private function audit(Database $database): void
    {
        (new Audit(new AuditDatabase($database)))->log(
            userId: 'user',
            event: 'users.create',
            resource: 'user/user',
            userAgent: 'agent',
            ip: '127.0.0.1',
        );
    }

    private function clean(Database $database): void
    {
        $collections = new Collections((string) $database->getTenant());

        $this->fixture->authorization->skip(static fn () => $collections->clean($database));

        $this->fixture->cache->flush();
    }

    private function collection(Database $database, string $id): ?Collection
    {
        return $this->fixture->authorization->skip(static fn (): ?Collection => $database->findCollection($id));
    }
}

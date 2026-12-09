<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Reference;
use PDO;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Audit\Adapter\Database as AuditDatabase;
use Utopia\Cache\Adapter\None as NoCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Database;

#[Group('relocation')]
final class ReferenceTest extends TestCase
{
    private const array SYSTEM = [
        'databases',
        'functions',
        'deployments',
        'variables',
        'migrations',
        'users',
        'sessions',
        'transactionLogs',
        'videosRenditions',
    ];

    public function testSimpleReferenceResolvesToItsClassifiedTarget(): void
    {
        $references = Reference::derive('sessions', ['userId', 'userInternalId'], self::SYSTEM);

        $this->assertCount(1, $references);
        $this->assertSame('userInternalId', $references[0]->internalIdColumn);
        $this->assertSame('userId', $references[0]->idColumn);
        $this->assertSame('users', $references[0]->targetCollection);
        $this->assertFalse($references[0]->isPolymorphic());
    }

    public function testRedirectedTargetIsNotDerivedFromThePrefix(): void
    {
        $references = Reference::derive(
            'videosRenditions',
            ['videoId', 'videoInternalId', 'profileId', 'profileInternalId'],
            self::SYSTEM,
        );

        $targets = [];
        foreach ($references as $reference) {
            $targets[$reference->internalIdColumn] = $reference->targetCollection;
        }

        $this->assertSame([
            'videoInternalId' => 'videos',
            'profileInternalId' => 'videosProfiles',
        ], $targets);
    }

    public function testPlatformPointersAreNotSwept(): void
    {
        $this->assertSame([], Reference::derive(
            'functions',
            ['installationId', 'installationInternalId', 'repositoryId', 'repositoryInternalId', 'scheduleId', 'scheduleInternalId'],
            self::SYSTEM,
        ));
    }

    public function testTranslatorOwnedReferencesAreNotSwept(): void
    {
        $this->assertSame([], Reference::derive(
            'transactionLogs',
            ['transactionInternalId', 'databaseInternalId', 'collectionInternalId', 'documentId'],
            self::SYSTEM,
        ));
    }

    public function testPolymorphicTypesAreMappedPerCollection(): void
    {
        $variables = Reference::derive('variables', ['resourceId', 'resourceInternalId', 'resourceType'], self::SYSTEM)[0];
        $deployments = Reference::derive('deployments', ['resourceId', 'resourceInternalId', 'resourceType'], self::SYSTEM)[0];

        $this->assertTrue($variables->isPolymorphic());
        $this->assertSame('resourceType', $variables->typeColumn);
        $this->assertSame('functions', $variables->target('function'));
        $this->assertFalse($variables->knows('functions'));

        $this->assertSame('functions', $deployments->target('functions'));
        $this->assertFalse($deployments->knows('function'));
    }

    public function testPolymorphicTypeWithoutAProjectRowIsKnownButHasNoTarget(): void
    {
        $variables = Reference::derive('variables', ['resourceId', 'resourceInternalId', 'resourceType'], self::SYSTEM)[0];
        $migrations = Reference::derive('migrations', ['resourceId', 'resourceInternalId', 'resourceType'], self::SYSTEM)[0];

        $this->assertTrue($variables->knows('project'));
        $this->assertNull($variables->target('project'));
        $this->assertTrue($migrations->knows('collection'));
        $this->assertNull($migrations->target('collection'));
        $this->assertSame('databases', $migrations->target('documentsdb'));
        $this->assertSame('buckets', $migrations->target('bucket'));
    }

    public function testMissingSiblingSkipsTheReference(): void
    {
        $this->assertSame([], Reference::derive('sessions', ['userInternalId'], self::SYSTEM));
        $this->assertSame([], Reference::derive('variables', ['resourceId', 'resourceInternalId'], self::SYSTEM));
    }

    public function testUserCollectionsAreNeverCovered(): void
    {
        $attributes = ['userId', 'userInternalId'];

        $this->assertSame([], Reference::unclassified('_1_2', ['probeInternalId'], self::SYSTEM), 'A junction is never swept, so nothing in it is reported');
        $this->assertSame([], Reference::derive('database_1_collection_2', $attributes, self::SYSTEM));
        $this->assertSame([], Reference::unclassified('database_1_collection_2', $attributes, self::SYSTEM));
    }

    public function testDatabaseAndBucketMetadataTablesAreCovered(): void
    {
        $database = Reference::derive('database_7', ['databaseId', 'databaseInternalId'], self::SYSTEM);
        $bucket = Reference::derive('bucket_7', ['bucketId', 'bucketInternalId'], self::SYSTEM);
        $uuid = Reference::derive('database_01936f4e-7b2a-7c3d-8e4f-5a6b7c8d9e0f', ['databaseId', 'databaseInternalId'], self::SYSTEM);

        $this->assertSame('databases', $database[0]->targetCollection);
        $this->assertSame('buckets', $bucket[0]->targetCollection);
        $this->assertSame('databases', $uuid[0]->targetCollection, 'A MongoDB database table is named by its UUID sequence');
    }

    public function testUnclassifiedInternalIdIsReported(): void
    {
        $this->assertSame(
            ['gizmoInternalId'],
            Reference::unclassified('functions', ['gizmoId', 'gizmoInternalId', 'deploymentId', 'deploymentInternalId'], self::SYSTEM),
        );
    }

    public function testAReferenceToARetiredCollectionIsClassifiedAndNeverSwept(): void
    {
        $attributes = ['resourceId', 'resourceInternalId', 'resourceType', 'buildId', 'buildInternalId'];

        $this->assertSame(
            [],
            Reference::unclassified('deployments', $attributes, self::SYSTEM),
            'Deployments created before builds were retired keep buildInternalId, which must not fail verification',
        );
        $this->assertSame(
            ['resourceInternalId'],
            \array_map(static fn (Reference $reference): string => $reference->internalIdColumn, Reference::derive('deployments', $attributes, self::SYSTEM)),
            'Nothing reads a retired build, so its sequence is left alone',
        );
    }

    public function testAnInstallationOnAnOlderIdentitiesSchemaIsAPlatformPointer(): void
    {
        $attributes = ['userId', 'userInternalId', 'installationId', 'installationInternalId'];
        $system = [...self::SYSTEM, 'identities'];

        $this->assertSame(
            [],
            Reference::unclassified('identities', $attributes, $system),
            'Identities created while they linked an installation keep installationInternalId, which names a console row',
        );
        $this->assertSame(
            ['userInternalId'],
            \array_map(static fn (Reference $reference): string => $reference->internalIdColumn, Reference::derive('identities', $attributes, $system)),
        );
    }

    public function testEveryInternalIdOfTheRealProjectSchemaIsClassified(): void
    {
        $collections = Schema::collections();
        $audit = new AuditDatabase(new Database(new SQLite(new PDO('sqlite::memory:')), new Cache(new NoCache())));
        $system = [...\array_map(\strval(...), \array_keys($collections['projects'])), $audit->getCollectionName()];

        $schemas = [];
        foreach ($collections['projects'] as $id => $collection) {
            $schemas[$id] = $this->keys($collection['attributes']);
        }
        $schemas[$audit->getCollectionName()] = $this->keys($audit->getAttributes());
        $schemas['database_1'] = $this->keys($collections['databases']['collections']['attributes']);
        $schemas['database_2'] = $this->keys($collections['vectorsdb']['collections']['attributes']);
        $schemas['bucket_1'] = $this->keys($collections['buckets']['files']['attributes']);

        foreach ($schemas as $id => $attributes) {
            $this->assertSame(['probeInternalId'], Reference::unclassified($id, ['probeInternalId'], $system), "{$id} must be covered, so an internal id nobody classified is reported");
            $this->assertSame([], Reference::unclassified($id, $attributes, $system), "every *InternalId of {$id} must be classified");

            foreach (Reference::derive($id, $attributes, $system) as $reference) {
                $targets = $reference->isPolymorphic() ? \array_filter($reference->types) : [$reference->targetCollection];
                foreach ($targets as $target) {
                    $this->assertContains($target, $system, "{$id}.{$reference->internalIdColumn} must target a project collection");
                }
            }
        }
    }

    /**
     * @param array<Attribute> $attributes
     * @return list<string>
     */
    private function keys(array $attributes): array
    {
        return \array_values(\array_map(static fn (Attribute $attribute): string => $attribute->key, $attributes));
    }
}

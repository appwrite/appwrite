<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\PlatformReference;
use Appwrite\Database\Migration\Repoint;
use PDO;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None as NoCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Hook\Permissions;
use Utopia\Database\Hook\Tenancy;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Query\Schema\ColumnType;

#[Group('relocation')]
final class RepointTest extends TestCase
{
    private const string TENANT = '5';

    private const string OTHER_TENANT = '6';

    private const string PROJECT = 'project';

    private const string SOURCE_SEQUENCE = '999999';

    private const string NAMESPACE = '_projects';

    private const string OPENSSL_KEY = 'repoint-test-key';

    private const array ENVIRONMENT = [
        '_APP_OPENSSL_KEY_CURRENT' => '1',
        '_APP_OPENSSL_KEY_V1' => self::OPENSSL_KEY,
    ];

    private const array PLATFORM = ['schedules', 'rules', 'ruleRecords', 'repositories', 'insights', 'monitors'];

    private const array PROJECT_COLLECTIONS = ['functions', 'sites', 'deployments', 'messages', 'databases', 'buckets', 'users'];

    private const array PLATFORM_COLUMNS = [
        'projects.teamInternalId',
        'schedules.projectInternalId',
        'platforms.projectInternalId',
        'keys.resourceInternalId',
        'transfers.resourceInternalId',
        'transfers.senderInternalId',
        'transfers.recipientInternalId',
        'webhooks.projectInternalId',
        'monitors.teamInternalId',
        'monitors.projectInternalId',
        'monitorAlerts.monitorInternalId',
        'monitorAlerts.teamInternalId',
        'monitorAlerts.projectInternalId',
        'escalations.teamInternalId',
        'notifications.projectInternalId',
        'notifications.teamInternalId',
        'notifications.resourceInternalId',
        'notifications.parentResourceInternalId',
        'rules.projectInternalId',
        'ruleRecords.projectInternalId',
        'ruleRecords.ruleInternalId',
        'installations.projectInternalId',
        'repositories.installationInternalId',
        'repositories.projectInternalId',
        'vcsComments.installationInternalId',
        'vcsComments.projectInternalId',
        'reports.projectInternalId',
        'reports.appInternalId',
        'insights.projectInternalId',
        'insights.reportInternalId',
        'tokens.userInternalId',
        'authenticators.userInternalId',
        'challenges.userInternalId',
        'sessions.userInternalId',
        'sessions.deviceInternalId',
        'devices.activeSessionInternalId',
        'identities.userInternalId',
        'memberships.userInternalId',
        'memberships.teamInternalId',
        'messages.scheduleInternalId',
        'pushLedger.topicInternalId',
        'pushLedger.messageInternalId',
        'subscribers.targetInternalId',
        'subscribers.userInternalId',
        'subscribers.topicInternalId',
        'targets.userInternalId',
        'targets.sessionInternalId',
        'targets.providerInternalId',
        'presenceLogs.userInternalId',
    ];

    private Database $platform;

    private Database $destination;

    private Authorization $authorization;

    private Document $project;

    /** @var array<string, string|false> */
    private array $environment = [];

    protected function setUp(): void
    {
        foreach (self::ENVIRONMENT as $variable => $value) {
            $this->environment[$variable] = \getenv($variable);
            \putenv($variable . '=' . $value);
        }

        $this->authorization = new Authorization();
        $this->platform = $this->platformDatabase();
        $this->destination = $this->destinationDatabase();
        $this->project = new Document(['$id' => self::PROJECT, '$sequence' => self::TENANT]);

        $console = Config::getParam('collections', [])['console'];
        foreach (self::PLATFORM as $collection) {
            $this->platform->createCollection(Collection::create(
                id: $collection,
                attributes: $console[$collection]['attributes'],
                permissions: [Permission::create(Role::any()), Permission::read(Role::any()), Permission::update(Role::any())],
            ));
        }

        $this->destination->withTenant(null, function (): void {
            foreach (self::PROJECT_COLLECTIONS as $collection) {
                $this->destination->createCollection(Collection::create(
                    id: $collection,
                    permissions: [Permission::create(Role::any()), Permission::read(Role::any())],
                ));
            }
        });
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $variable => $value) {
            \putenv($value === false ? $variable : $variable . '=' . $value);
        }
    }

    public function testDeletesWorkerFindsTheRelocatedFunctionsPlatformRows(): void
    {
        $function = $this->relocateFunction();
        $sequence = (string) $function->getSequence();
        $this->assertNotSame(self::SOURCE_SEQUENCE, $sequence, 'the destination must renumber the function');

        (new Repoint())->run($this->platform, $this->destination, $this->project);

        $this->assertSame(['schedule'], $this->ids('schedules', [
            Query::equal('resourceType', [SCHEDULE_RESOURCE_TYPE_FUNCTION]),
            Query::equal('resourceInternalId', [$sequence]),
        ]));
        $this->assertSame(['rule'], $this->ids('rules', [
            Query::equal('deploymentResourceType', ['function']),
            Query::equal('deploymentResourceInternalId', [$sequence]),
            Query::equal('projectInternalId', [self::TENANT]),
        ]));
        $this->assertSame(['repository'], $this->ids('repositories', [
            Query::equal('projectInternalId', [self::TENANT]),
            Query::equal('resourceInternalId', [$sequence]),
            Query::equal('resourceType', ['function']),
        ]));
    }

    public function testATenantSharingAUidNeverLendsItsSequence(): void
    {
        $function = $this->relocateFunction();
        $other = $this->destinationRow('functions', 'fn', self::OTHER_TENANT);
        $this->assertNotSame((string) $other->getSequence(), (string) $function->getSequence());

        (new Repoint())->run($this->platform, $this->destination, $this->project);

        $this->assertSame((string) $function->getSequence(), $this->pointer('schedules', 'schedule', 'resourceInternalId'));
    }

    public function testRepointsEveryPointerOfTheProject(): void
    {
        $function = $this->relocateFunction();
        $deployment = $this->destinationDocument('deployments', 'deployment');
        $message = $this->destinationRow('messages', 'message');
        $database = $this->destinationRow('databases', 'database');
        $site = $this->destinationRow('sites', 'site');
        $bucket = $this->destinationRow('buckets', 'bucket');

        $this->platformRow('schedules', 'message', ['resourceType' => SCHEDULE_RESOURCE_TYPE_MESSAGE, 'resourceId' => 'message', 'projectId' => self::PROJECT]);
        $this->platformRow('insights', 'insight', [
            'resourceType' => RESOURCE_TYPE_DATABASES,
            'resourceId' => 'database',
            'parentResourceType' => RESOURCE_TYPE_FUNCTIONS,
            'parentResourceId' => 'fn',
            'parentResourceInternalId' => self::SOURCE_SEQUENCE,
            'projectInternalId' => self::TENANT,
        ]);
        $this->platformRow('monitors', 'bucket', ['resourceType' => 'bucket', 'resourceId' => 'bucket', 'projectInternalId' => self::TENANT]);
        $this->platformRow('monitors', 'site', ['resourceType' => 'site', 'resourceId' => 'site', 'projectInternalId' => self::TENANT]);
        $this->platformRow('monitors', 'database', ['resourceType' => 'database', 'resourceId' => 'database', 'projectInternalId' => self::TENANT]);

        $changed = (new Repoint())->run($this->platform, $this->destination, $this->project);

        $this->assertSame(10, $changed);
        $this->assertSame((string) $function->getSequence(), $this->pointer('schedules', 'schedule', 'resourceInternalId'));
        $this->assertSame((string) $deployment->getSequence(), $this->pointer('rules', 'rule', 'deploymentInternalId'));
        $this->assertSame((string) $function->getSequence(), $this->pointer('rules', 'rule', 'deploymentResourceInternalId'));
        $this->assertSame((string) $function->getSequence(), $this->pointer('repositories', 'repository', 'resourceInternalId'));
        $this->assertSame((string) $message->getSequence(), $this->pointer('schedules', 'message', 'resourceInternalId'));
        $this->assertSame((string) $database->getSequence(), $this->pointer('insights', 'insight', 'resourceInternalId'));
        $this->assertSame((string) $function->getSequence(), $this->pointer('insights', 'insight', 'parentResourceInternalId'));
        $this->assertSame((string) $bucket->getSequence(), $this->pointer('monitors', 'bucket', 'resourceInternalId'));
        $this->assertSame((string) $site->getSequence(), $this->pointer('monitors', 'site', 'resourceInternalId'));
        $this->assertSame((string) $database->getSequence(), $this->pointer('monitors', 'database', 'resourceInternalId'));
    }

    public function testRepointIsIdempotentAndWritesOnlyThePointer(): void
    {
        $this->relocateFunction();
        $before = $this->platformDocument('schedules', 'schedule');

        $first = (new Repoint())->run($this->platform, $this->destination, $this->project);
        $second = (new Repoint())->run($this->platform, $this->destination, $this->project);

        $after = $this->platformDocument('schedules', 'schedule');
        $this->assertGreaterThan(0, $first);
        $this->assertSame(0, $second, 'a converged project changes nothing on a re-run');
        $this->assertSame($before->getAttribute('schedule'), $after->getAttribute('schedule'));
        $this->assertSame($before->getAttribute('resourceUpdatedAt'), $after->getAttribute('resourceUpdatedAt'));
        $this->assertSame($before->getAttribute('active'), $after->getAttribute('active'));
        $this->assertSame($before->getAttribute('data'), $after->getAttribute('data'));
    }

    public function testRepointsEveryPageOfAProject(): void
    {
        $count = 101;
        $sequences = [];
        for ($index = 0; $index < $count; $index++) {
            $id = 'fn' . $index;
            $sequences[$id] = (string) $this->destinationRow('functions', $id)->getSequence();
            $this->platformRow('schedules', $id, ['resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'resourceId' => $id, 'projectId' => self::PROJECT]);
        }

        $changed = (new Repoint())->run($this->platform, $this->destination, $this->project);

        $this->assertSame($count, $changed);
        foreach ($sequences as $id => $sequence) {
            $this->assertSame($sequence, $this->pointer('schedules', $id, 'resourceInternalId'), "schedule {$id} must be repointed");
        }
    }

    public function testLeavesPlatformTypesUnknownTypesDanglingUidsAndOtherProjectsAlone(): void
    {
        $this->relocateFunction();
        $this->platformRow('schedules', 'execution', ['resourceType' => SCHEDULE_RESOURCE_TYPE_EXECUTION, 'resourceId' => 'fn', 'projectId' => self::PROJECT]);
        $this->platformRow('schedules', 'escalation', ['resourceType' => SCHEDULE_RESOURCE_TYPE_ESCALATION, 'resourceId' => 'fn', 'projectId' => self::PROJECT]);
        $this->platformRow('schedules', 'unknown', ['resourceType' => 'gizmo', 'resourceId' => 'fn', 'projectId' => self::PROJECT]);
        $this->platformRow('schedules', 'dangling', ['resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'resourceId' => 'ghost', 'projectId' => self::PROJECT]);
        $this->platformRow('schedules', 'other', ['resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'resourceId' => 'fn', 'projectId' => 'other']);
        $this->platformRow('repositories', 'reviews', [
            'projectId' => self::PROJECT,
            'projectInternalId' => self::TENANT,
            'resourceType' => RESOURCE_TYPE_REVIEWS,
            'resourceId' => self::PROJECT,
        ]);
        $this->platformRow('monitors', 'project', ['resourceType' => 'project', 'resourceId' => self::PROJECT, 'projectInternalId' => self::TENANT]);

        (new Repoint())->run($this->platform, $this->destination, $this->project);

        foreach (['execution', 'escalation', 'unknown', 'dangling', 'other'] as $id) {
            $this->assertSame(self::SOURCE_SEQUENCE, $this->pointer('schedules', $id, 'resourceInternalId'), "schedule {$id} must keep its pointer");
        }
        $this->assertSame(self::SOURCE_SEQUENCE, $this->pointer('repositories', 'reviews', 'resourceInternalId'));
        $this->assertSame(self::SOURCE_SEQUENCE, $this->pointer('monitors', 'project', 'resourceInternalId'));
    }

    public function testAMonitorScheduleKeepsItsPointerAndPassesVerification(): void
    {
        $this->platformRow('schedules', 'monitor', ['resourceType' => SCHEDULE_RESOURCE_TYPE_MONITOR, 'resourceId' => 'monitor', 'projectId' => self::PROJECT]);

        (new Repoint())->run($this->platform, $this->destination, $this->project);

        $this->assertSame(self::SOURCE_SEQUENCE, $this->pointer('schedules', 'monitor', 'resourceInternalId'));
        $this->assertSame([], (new Repoint())->verify($this->platform, $this->destination, $this->project));
    }

    public function testAMissingDestinationCollectionLeavesItsPointersAlone(): void
    {
        $this->destination->withTenant(null, function (): void {
            $this->destination->deleteCollection('messages');
        });
        $this->platformRow('schedules', 'message', ['resourceType' => SCHEDULE_RESOURCE_TYPE_MESSAGE, 'resourceId' => 'message', 'projectId' => self::PROJECT]);

        $changed = (new Repoint())->run($this->platform, $this->destination, $this->project);

        $this->assertSame(0, $changed);
        $this->assertSame(self::SOURCE_SEQUENCE, $this->pointer('schedules', 'message', 'resourceInternalId'));
    }

    public function testVerificationReportsWhatARunWouldStillRepointAndChangesNothing(): void
    {
        $function = $this->relocateFunction();

        $issues = (new Repoint())->verify($this->platform, $this->destination, $this->project);

        $this->assertContains('platform schedules.resourceInternalId: 1 pointer(s) name the wrong destination row', $issues);
        $this->assertSame(self::SOURCE_SEQUENCE, $this->pointer('schedules', 'schedule', 'resourceInternalId'), 'verification must not write');

        (new Repoint())->run($this->platform, $this->destination, $this->project);

        $this->assertSame((string) $function->getSequence(), $this->pointer('schedules', 'schedule', 'resourceInternalId'));
        $this->assertSame([], (new Repoint())->verify($this->platform, $this->destination, $this->project));
    }

    public function testVerificationReportsATypeNoPointerIsClassifiedFor(): void
    {
        $this->platformRow('schedules', 'unknown', ['resourceType' => 'gizmo', 'resourceId' => 'fn', 'projectId' => self::PROJECT]);

        $this->assertSame(
            ["platform schedules.resourceInternalId: rows of type 'gizmo' name no classified collection, so they keep their source sequences"],
            (new Repoint())->verify($this->platform, $this->destination, $this->project),
        );
    }

    public function testARowHoldingNoPointerIsNotAnUnclassifiedType(): void
    {
        $this->platformRow('rules', 'api', [
            'projectInternalId' => self::TENANT,
            'type' => 'api',
            'deploymentResourceType' => '',
            'deploymentResourceId' => '',
            'deploymentResourceInternalId' => '',
        ]);

        $this->assertSame([], (new Repoint())->verify($this->platform, $this->destination, $this->project));

        $this->authorization->skip(fn (): Document => $this->platform->updateDocument('rules', 'api', new Document(['deploymentResourceInternalId' => self::SOURCE_SEQUENCE])));

        $this->assertSame(
            ["platform rules.deploymentResourceInternalId: rows of type '' name no classified collection, so they keep their source sequences"],
            (new Repoint())->verify($this->platform, $this->destination, $this->project),
            'A row of no type that does hold a pointer is still reported',
        );
    }

    public function testEveryWriterTypeIsMapped(): void
    {
        $writers = [
            'schedules.resourceInternalId' => $this->constants('SCHEDULE_RESOURCE_TYPE_'),
            'rules.deploymentResourceInternalId' => ['function', 'site'],
            'repositories.resourceInternalId' => ['function', 'site', RESOURCE_TYPE_REVIEWS],
            'insights.resourceInternalId' => [RESOURCE_TYPE_DATABASES, RESOURCE_TYPE_FUNCTIONS, RESOURCE_TYPE_SITES, 'tables', 'indexes'],
            'insights.parentResourceInternalId' => [RESOURCE_TYPE_DATABASES, 'tables'],
            'monitors.resourceInternalId' => \array_map(\strval(...), \array_keys(Schema::alerts()['resources'])),
        ];

        $references = $this->references();
        $polymorphic = \array_keys(\array_filter($references, static fn (PlatformReference $reference): bool => $reference->isPolymorphic()));
        $this->assertEqualsCanonicalizing($polymorphic, \array_keys($writers), 'every polymorphic pointer has its writers enumerated');

        foreach ($writers as $key => $types) {
            foreach ($types as $type) {
                $this->assertTrue($references[$key]->knows($type), "{$key} has no mapping for the '{$type}' its writers store");
            }
        }
    }

    public function testEveryMonitoredResourceResolvesToItsCollection(): void
    {
        $monitors = $this->references()['monitors.resourceInternalId'];

        foreach (Schema::alerts()['resources'] as $type => $resource) {
            $this->assertSame($resource['collection'] ?? null, $monitors->resolve($type), "a monitor of a {$type} must point where the monitor writer resolved it");
        }
    }

    public function testEveryPlatformInternalIdIsAPointerOrPlatformInternal(): void
    {
        $collections = Schema::collections();
        $references = $this->references();
        $projects = \array_keys($collections['projects']);

        foreach ($references as $key => $reference) {
            $this->assertArrayHasKey($reference->collection, $collections['console'], "{$key} must name a platform collection");
            foreach (\array_filter($reference->isPolymorphic() ? $reference->types : [$reference->target]) as $target) {
                $this->assertContains($target, $projects, "{$key} must point at a project collection");
            }
        }

        $columns = [];
        foreach ($collections['console'] as $collection => $definition) {
            foreach ($definition['attributes'] as $attribute) {
                if (\str_ends_with($attribute->key, 'InternalId')) {
                    $columns[] = "{$collection}.{$attribute->key}";
                }
            }
        }

        foreach ($columns as $key) {
            $this->assertTrue(
                isset($references[$key]) || \in_array($key, self::PLATFORM_COLUMNS, true),
                "{$key} is neither repointed nor listed as platform-internal",
            );
        }

        $this->assertSame([], \array_values(\array_diff(self::PLATFORM_COLUMNS, $columns)), 'every listed platform-internal column must exist in the platform schema');
        $this->assertSame([], \array_values(\array_intersect(self::PLATFORM_COLUMNS, \array_keys($references))), 'a repointed column must not also be listed as platform-internal');
    }

    private function relocateFunction(): Document
    {
        $function = $this->destinationRow('functions', 'fn');
        $this->destinationRow('deployments', 'deployment');

        $this->platformRow('schedules', 'schedule', [
            'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION,
            'resourceId' => 'fn',
            'resourceUpdatedAt' => '2026-01-01 00:00:00.000',
            'projectId' => self::PROJECT,
            'projectInternalId' => self::TENANT,
            'schedule' => '0 * * * *',
            'active' => true,
            'region' => 'default',
        ]);
        $this->platformRow('rules', 'rule', [
            'projectId' => self::PROJECT,
            'projectInternalId' => self::TENANT,
            'domain' => 'fn.example.com',
            'deploymentResourceType' => 'function',
            'deploymentResourceId' => 'fn',
            'deploymentId' => 'deployment',
            'deploymentInternalId' => self::SOURCE_SEQUENCE,
        ]);
        $this->platformRow('repositories', 'repository', [
            'projectId' => self::PROJECT,
            'projectInternalId' => self::TENANT,
            'resourceType' => 'function',
            'resourceId' => 'fn',
        ]);

        return $function;
    }

    private function destinationRow(string $collection, string $id, string $tenant = self::TENANT): Document
    {
        return $this->destination->withTenant($tenant, fn (): Document => $this->destination->createDocument($collection, new Document([
            '$id' => $id,
            '$permissions' => [Permission::read(Role::any())],
        ])));
    }

    private function destinationDocument(string $collection, string $id): Document
    {
        return $this->destination->withTenant(self::TENANT, fn (): Document => $this->authorization->skip(
            fn (): Document => $this->destination->getDocument($collection, $id),
        ));
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function platformRow(string $collection, string $id, array $attributes): void
    {
        $pointer = $collection === 'rules' ? 'deploymentResourceInternalId' : 'resourceInternalId';

        $this->platform->createDocument($collection, new Document([
            ...$this->required($collection),
            '$id' => $id,
            '$permissions' => [Permission::read(Role::any())],
            $pointer => self::SOURCE_SEQUENCE,
            ...$attributes,
        ]));
    }

    /**
     * @return array<string, mixed>
     */
    private function required(string $collection): array
    {
        $values = [];
        foreach (Config::getParam('collections', [])['console'][$collection]['attributes'] as $attribute) {
            if (!$attribute->required) {
                continue;
            }

            $placeholder = match ($attribute->type) {
                ColumnType::Integer, ColumnType::BigInteger => 0,
                ColumnType::Double => 0.0,
                ColumnType::Boolean => false,
                ColumnType::Datetime => '2026-01-01 00:00:00.000',
                ColumnType::Id => '1',
                default => $attribute->format?->options['elements'][0] ?? 'x',
            };
            $values[$attribute->key] = $attribute->array ? [] : $placeholder;
        }

        return $values;
    }

    private function platformDocument(string $collection, string $id): Document
    {
        return $this->authorization->skip(fn (): Document => $this->platform->getDocument($collection, $id));
    }

    private function pointer(string $collection, string $id, string $column): string
    {
        return (string) $this->platformDocument($collection, $id)->getAttribute($column);
    }

    /**
     * @param array<Query> $queries
     * @return list<string>
     */
    private function ids(string $collection, array $queries): array
    {
        return \array_values(\array_map(
            static fn (Document $document): string => $document->getId(),
            $this->authorization->skip(fn (): array => $this->platform->find($collection, $queries)),
        ));
    }

    /**
     * @return list<string>
     */
    private function constants(string $prefix): array
    {
        return \array_values(\array_filter(
            \get_defined_constants(),
            static fn (string $name): bool => \str_starts_with($name, $prefix),
            ARRAY_FILTER_USE_KEY,
        ));
    }

    /**
     * @return array<string, PlatformReference>
     */
    private function references(): array
    {
        $references = [];
        foreach (PlatformReference::all() as $reference) {
            $references["{$reference->collection}.{$reference->column}"] = $reference;
        }

        return $references;
    }

    private function platformDatabase(): Database
    {
        $database = $this->database()->setNamespace('console');
        $database->addHook(new Permissions());
        $database->create();

        return $database;
    }

    private function destinationDatabase(): Database
    {
        $database = $this->database()
            ->setNamespace(self::NAMESPACE)
            ->setSharedTables(true)
            ->setGlobalCollections(self::PROJECT_COLLECTIONS)
            ->setTenant(self::TENANT);
        $database->addHook(new Permissions());
        $database->addHook(new Tenancy());
        $database->withTenant(null, fn (): bool => $database->create());

        return $database;
    }

    private function database(): Database
    {
        $adapter = new SQLite(new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]));

        return (new Database($adapter, new Cache(new NoCache())))
            ->setAuthorization($this->authorization)
            ->setDatabase('repoint');
    }
}

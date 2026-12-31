<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Workers;

use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Workers\Migrations;
use Appwrite\Usage\Context;
use PHPUnit\Framework\MockObject\MockObject;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Migration\Destination;
use Utopia\Migration\Destinations\Appwrite as DestinationAppwrite;
use Utopia\Migration\Resource;
use Utopia\Migration\Source;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Queue\Queue;

final class MigrationsTest extends TestCase
{
    public function testSuccessHooksRunBeforeCompletedMigrationIsPersisted(): void
    {
        $events = [];
        $source = $this->createSourceMock();
        $destination = $this->createDestinationMock();

        $destination
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'destination:success';
            });
        $source
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'source:success';
            });
        $source->expects($this->never())->method('error');
        $destination->expects($this->never())->method('error');

        $migration = $this->createMigration();
        $processor = $this->createProcessor($source, $destination, $events);

        $this->process($processor, $migration);

        $this->assertSame('completed', $migration->getAttribute('status'));
        $this->assertSame('finished', $migration->getAttribute('stage'));
        $this->assertSame([
            'persist:processing:processing',
            'persist:processing:migrating',
            'destination:success',
            'source:success',
            'persist:completed:finished',
        ], $events);
    }

    public function testThrowingSourceSuccessHookPersistsFailedMigrationWithoutRerunningHooks(): void
    {
        $events = [];
        $source = $this->createSourceMock();
        $destination = $this->createDestinationMock();

        $destination
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'destination:success';
            });
        $source
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'source:success';
                throw new \RuntimeException('Finalization failed');
            });
        $source
            ->expects($this->once())
            ->method('error')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'source:error';
            });
        $destination
            ->expects($this->once())
            ->method('error')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'destination:error';
            });

        $migration = $this->createMigration();
        $processor = $this->createProcessor($source, $destination, $events);

        $this->process($processor, $migration);

        $this->assertSame('failed', $migration->getAttribute('status'));
        $this->assertSame('finished', $migration->getAttribute('stage'));
        $this->assertSame([
            'persist:processing:processing',
            'persist:processing:migrating',
            'destination:success',
            'source:success',
            'source:error',
            'destination:error',
            'persist:failed:finished',
        ], $events);
        $this->assertNotContains('persist:completed:finished', $events);
    }

    /**
     * The archive and restoration rows are what the product reads, so they are
     * stamped before the migration's own copy of the outcome — a process that dies
     * between the two writes must lose the internal record, not the customer's.
     */
    public function testFailureHooksRunBeforeFailedMigrationIsPersisted(): void
    {
        $events = [];
        $source = $this->createSourceMock();
        $destination = $this->createDestinationMock();

        $destination
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function (): void {
                throw new \RuntimeException('Upload failed');
            });
        $source
            ->expects($this->once())
            ->method('error')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'source:error';
            });
        $destination
            ->expects($this->once())
            ->method('error')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'destination:error';
            });

        $migration = $this->createMigration();

        $this->process($this->createProcessor($source, $destination, $events), $migration);

        $this->assertSame(
            ['source:error', 'destination:error', 'persist:failed:finished'],
            \array_slice($events, -3)
        );
    }

    /**
     * Each hook owns a different record of the failure, so one throwing must not
     * take the other's write down with it.
     */
    public function testAThrowingSourceErrorHookStillLetsTheDestinationRecordTheFailure(): void
    {
        $events = [];
        $source = $this->createSourceMock();
        $destination = $this->createDestinationMock();

        $destination
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function (): void {
                throw new \RuntimeException('Upload failed');
            });
        $source
            ->expects($this->once())
            ->method('error')
            ->willThrowException(new \RuntimeException('Lock release failed'));
        $destination
            ->expects($this->once())
            ->method('error')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'destination:error';
            });

        $migration = $this->createMigration();

        $this->process($this->createProcessor($source, $destination, $events), $migration);

        $this->assertContains('destination:error', $events);
        $this->assertSame('persist:failed:finished', \end($events));
        $this->assertSame('failed', $migration->getAttribute('status'));
    }

    public function testAnAppwriteDestinationIsToldWhichRuntimesToReplace(): void
    {
        $events = [];
        $source = $this->createSourceMock();
        $destination = $this->createMock(DestinationAppwrite::class);
        $destination->method('getErrors')->willReturn([]);
        $destination
            ->expects($this->once())
            ->method('setRuntimes')
            ->with(['node-18.0' => 'node-22'], ['node-18.0' => 'node-22', 'node-20.0' => 'node-22'])
            ->willReturnSelf();

        $saved = \array_map(Config::getParam(...), ['runtimes', 'runtimes-enabled', 'runtime-stages']);
        Config::setParam('runtimes', ['node-18.0' => ['key' => 'node'], 'node-20.0' => ['key' => 'node'], 'node-22' => ['key' => 'node']]);
        Config::setParam('runtimes-enabled', ['functions' => ['node-20.0', 'node-22'], 'sites' => ['node-22']]);
        Config::setParam('runtime-stages', RuntimeStages::fromJson(''));

        try {
            $this->process($this->createProcessor($source, $destination, $events), $this->createMigration());
        } finally {
            [$runtimes, $enabled, $stages] = $saved;
            Config::setParam('runtimes', $runtimes);
            Config::setParam('runtimes-enabled', $enabled);
            Config::setParam('runtime-stages', $stages);
        }
    }

    public function testNullResourceTypeUsesEmptyResourceSelector(): void
    {
        $events = [];
        $source = $this->createSourceMock();
        $destination = $this->createDestinationMock();

        $destination
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'destination:success';
            });
        $source
            ->expects($this->once())
            ->method('success')
            ->willReturnCallback(static function () use (&$events): void {
                $events[] = 'source:success';
            });
        $source->expects($this->never())->method('error');
        $destination->expects($this->never())->method('error');

        $migration = $this->createMigration(null);
        $processor = $this->createProcessor($source, $destination, $events);

        $this->process($processor, $migration);

        $this->assertSame('completed', $migration->getAttribute('status'));
        $this->assertSame([
            'persist:processing:processing',
            'persist:processing:migrating',
            'destination:success',
            'source:success',
            'persist:completed:finished',
        ], $events);
    }

    public function testResourceContextUsesCanonicalRelationFields(): void
    {
        $worker = new class () extends Migrations {
            /**
             * @return array{resourceId: string, resourceInternalId: string, resourceType: string, parentResourceId: string, parentResourceInternalId: string, parentResourceType: string}
             */
            public function context(Document $migration): array
            {
                return $this->resolveResourceContext($migration);
            }
        };

        $this->assertSame([
            'resourceId' => 'table-a',
            'resourceInternalId' => '201',
            'resourceType' => Resource::TYPE_COLLECTION,
            'parentResourceId' => 'database-a',
            'parentResourceInternalId' => '101',
            'parentResourceType' => Resource::TYPE_DATABASE,
        ], $worker->context(new Document([
            'resourceId' => 'table-a',
            'resourceInternalId' => '201',
            'resourceType' => Resource::TYPE_COLLECTION,
            'parentResourceId' => 'database-a',
            'parentResourceInternalId' => '101',
            'parentResourceType' => Resource::TYPE_DATABASE,
        ])));

        $this->assertSame([
            'resourceId' => 'table-a',
            'resourceInternalId' => '',
            'resourceType' => Resource::TYPE_COLLECTION,
            'parentResourceId' => 'database-a',
            'parentResourceInternalId' => '',
            'parentResourceType' => Resource::TYPE_DATABASE,
        ], $worker->context(new Document([
            'resourceId' => 'database-a:table-a',
            'resourceType' => Resource::TYPE_DATABASE,
        ])));
    }

    private function createSourceMock(): Source&MockObject
    {
        $target = $this->createMock(Source::class);
        $target->method('getErrors')->willReturn([]);
        $target->expects($this->once())->method('shutdown');
        $target->expects($this->once())->method('cleanUp');

        return $target;
    }

    private function createDestinationMock(): Destination&MockObject
    {
        $target = $this->createMock(Destination::class);
        $target->method('getErrors')->willReturn([]);
        $target->expects($this->once())->method('shutdown');
        $target->expects($this->once())->method('cleanUp');

        return $target;
    }

    private function createMigration(?string $resourceType = ''): Document
    {
        return new Document([
            '$id' => 'migration',
            '$sequence' => 1,
            'credentials' => [],
            'destination' => 'TestDestination',
            'options' => [],
            'resourceId' => '',
            'resourceType' => $resourceType,
            'resources' => [],
            'source' => 'TestSource',
            'stage' => 'pending',
            'status' => 'pending',
        ]);
    }

    /**
     * @param array<string> $events
     */
    private function createProcessor(Source $source, Destination $destination, array &$events): \Closure
    {
        $record = static function (string $event) use (&$events): void {
            $events[] = $event;
        };
        $worker = new class ($source, $destination, $record) extends Migrations {
            public function __construct(
                private readonly Source $migrationSource,
                private readonly Destination $migrationDestination,
                private readonly \Closure $record,
            ) {
            }

            public function process(
                Document $migration,
                Document $project,
                Realtime $queueForRealtime,
                MailPublisher $publisherForMails,
                Context $usage,
                UsagePublisher $publisherForUsage,
                Authorization $authorization,
            ): void {
                $this->project = $project;

                $this->processMigration(
                    $migration,
                    $queueForRealtime,
                    $publisherForMails,
                    $usage,
                    $publisherForUsage,
                    [],
                    $authorization,
                );
            }

            #[\Override]
            protected function generateAPIKey(Document $project, Document $migration): string
            {
                return 'key';
            }

            #[\Override]
            protected function processSource(Document $migration): Source
            {
                return $this->migrationSource;
            }

            #[\Override]
            protected function processDestination(Document $migration): Destination
            {
                return $this->migrationDestination;
            }

            #[\Override]
            protected function updateMigrationDocument(
                Document $migration,
                Document $project,
                Realtime $queueForRealtime,
            ): Document {
                ($this->record)('persist:'
                    . $migration->getAttribute('status')
                    . ':'
                    . $migration->getAttribute('stage'));

                return $migration;
            }
        };

        return $worker->process(...);
    }

    private function process(\Closure $processor, Document $migration): void
    {
        $publisher = $this->createStub(Publisher::class);
        $queue = new Queue('test');
        $host = \getenv('_APP_MIGRATION_HOST');
        \putenv('_APP_MIGRATION_HOST=localhost');

        try {
            $processor(
                $migration,
                new Document([
                    '$id' => 'project',
                    '$sequence' => 1,
                ]),
                new Realtime(),
                new MailPublisher($publisher, $queue),
                new Context(),
                new UsagePublisher($publisher, $queue),
                new Authorization(),
            );
        } finally {
            \putenv($host === false ? '_APP_MIGRATION_HOST' : '_APP_MIGRATION_HOST=' . $host);
        }
    }
}

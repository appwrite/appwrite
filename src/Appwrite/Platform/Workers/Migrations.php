<?php

namespace Appwrite\Platform\Workers;

use Ahc\Jwt\JWT;
use Appwrite\AppwriteException;
use Appwrite\Auth\Key;
use Appwrite\Auth\SigningKey;
use Appwrite\Client;
use Appwrite\Event\Message\Mail as MailMessage;
use Appwrite\Event\Message\Migration;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Extend\Exception;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Network\Validator\DeploymentHostname;
use Appwrite\Network\Validator\PublicHostname;
use Appwrite\Services\DocumentsDB;
use Appwrite\Services\TablesDB;
use Appwrite\Services\VectorsDB;
use Appwrite\Template\Template;
use Appwrite\Usage\Context;
use Utopia\Compression\Compression;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Authorization as AuthorizationException;
use Utopia\Database\Exception\Conflict;
use Utopia\Database\Exception\Restricted;
use Utopia\Database\Exception\Structure;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Locale\Locale;
use Utopia\Migration\Destination;
use Utopia\Migration\Destinations\Appwrite as DestinationAppwrite;
use Utopia\Migration\Destinations\CSV as DestinationCSV;
use Utopia\Migration\Destinations\JSON as DestinationJSON;
use Utopia\Migration\Destinations\OnDuplicate;
use Utopia\Migration\Exception as MigrationException;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Database\Database as ResourceDatabase;
use Utopia\Migration\Source;
use Utopia\Migration\Sources\Appwrite as SourceAppwrite;
use Utopia\Migration\Sources\CSV;
use Utopia\Migration\Sources\Firebase;
use Utopia\Migration\Sources\JSON;
use Utopia\Migration\Sources\NHost;
use Utopia\Migration\Sources\Supabase;
use Utopia\Migration\Target;
use Utopia\Migration\Transfer;
use Utopia\Platform\Action;
use Utopia\Queue\Message;
use Utopia\Span\Span;
use Utopia\Storage\Device;
use Utopia\System\System;
use Utopia\Validator\AnyOf;
use Utopia\Validator\Identifier;
use Utopia\Validator\Label;

class Migrations extends Action
{
    private const string SCOPE_PROBE_ID = 'migration-scope-probe';

    protected ?Database $dbForProject;
    protected ?Database $dbForPlatform;
    protected ?Device $deviceForMigrations;
    protected ?Device $deviceForFiles;
    protected ?Document $project;
    protected ?PublicHostname $publicHostname = null;
    protected ?DeploymentHostname $deploymentHostname = null;

    protected ?Document $sourceProject = null;

    /**
     * @var callable
     */
    protected mixed $getDatabasesDB;

    /**
     * @var callable(Document $databaseDSN): Database
     */
    protected mixed $getProjectDB;
    protected array $plan = [];

    /**
     * @var array<string, int>
     */
    protected array $sourceReport = [];

    public static function getName(): string
    {
        return 'migrations';
    }

    /**
     * @throws Exception
     */
    public function __construct()
    {
        $this
            ->desc('Migrations worker')
            ->inject('message')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('dbForPlatform')
            ->inject('getDatabasesDB')
            ->inject('getProjectDB')
            ->inject('queueForRealtime')
            ->inject('deviceForMigrations')
            ->inject('deviceForPlatformFiles')
            ->inject('publisherForMails')
            ->inject('usage')
            ->inject('publisherForUsage')
            ->inject('plan')
            ->inject('authorization')
            ->inject('publicHostname')
            ->inject('deploymentHostname')
            ->callback($this->action(...));
    }

    /**
     * @throws Exception
     */
    public function action(
        Message $message,
        Document $project,
        Database $dbForProject,
        Database $dbForPlatform,
        callable $getDatabasesDB,
        callable $getProjectDB,
        Realtime $queueForRealtime,
        Device $deviceForMigrations,
        Device $deviceForFiles,
        MailPublisher $publisherForMails,
        Context $usage,
        UsagePublisher $publisherForUsage,
        array $plan,
        Authorization $authorization,
        PublicHostname $publicHostname,
        DeploymentHostname $deploymentHostname,
    ): void {
        $migrationMessage = Migration::fromArray($message->getPayload());
        $this->getDatabasesDB = $getDatabasesDB;
        $this->getProjectDB = $getProjectDB;

        $this->deviceForMigrations = $deviceForMigrations;
        $this->deviceForFiles = $deviceForFiles;
        $this->plan = $plan;

        $migration = $migrationMessage->migration;

        if ($migration->isEmpty()) {
            throw new \Exception('Migration not found');
        }

        if ($project->getId() === 'console') {
            return;
        }

        if ($project->isEmpty()) {
            throw new \Exception('Project not found');
        }

        // Skip redeliveries of a migration that already finished or is still running
        $current = $dbForProject->getDocument('migrations', $migration->getId());
        $status = $current->getAttribute('status');
        $running = $status === 'processing'
            && \strtotime($current->getUpdatedAt()) >= \time() - MIGRATION_STALL_TIMEOUT;

        if ($status === 'completed' || $running) {
            Console::warning('Migration(' . $migration->getId() . ') is already ' . $status . ', skipping this delivery');
            return;
        }

        // Claim it: a concurrent delivery that read the same document conflicts here instead of running it twice.
        try {
            $dbForProject->withRequestTimestamp(
                new \DateTime($current->getUpdatedAt()),
                fn () => $dbForProject->updateDocument('migrations', $current->getId(), new Document([
                    'status' => 'processing',
                ]))
            );
        } catch (Conflict) {
            Console::warning('Migration(' . $migration->getId() . ') was claimed by another delivery, skipping this one');
            return;
        }

        $this->dbForProject = $dbForProject;
        $this->dbForPlatform = $dbForPlatform;
        $this->project = $project;
        $this->publicHostname = $publicHostname;
        $this->deploymentHostname = $deploymentHostname;

        $platform = $migrationMessage->platform ?: Config::getParam('platform', []);

        try {
            $this->processMigration(
                $migration,
                $queueForRealtime,
                $publisherForMails,
                $usage,
                $publisherForUsage,
                $platform,
                $authorization
            );
        } finally {
            $this->dbForProject = null;
            $this->dbForPlatform = null;
            $this->project = null;
            $this->publicHostname = null;
            $this->deploymentHostname = null;
            $this->deviceForMigrations = null;
            $this->deviceForFiles = null;
            $this->plan = [];
            $this->sourceReport = [];

            \gc_collect_cycles();
        }
    }

    /**
     * Migrations created before the API validated these parts are checked here too.
     *
     * @param array<string, mixed> $credentials
     */
    private function nhost(array $credentials): NHost
    {
        $label = new Label();
        $database = new AnyOf([new Identifier(63), new Label()], AnyOf::TYPE_STRING);

        if (!$label->isValid($credentials['subdomain']) || !$label->isValid($credentials['region']) || !$database->isValid($credentials['database'])) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'NHost subdomain, region or database name is invalid.');
        }

        $source = new NHost(
            $credentials['subdomain'],
            $credentials['region'],
            $credentials['adminSecret'],
            $credentials['database'],
            $credentials['username'],
            $credentials['password'],
            $credentials['port'],
        );

        // Connect Postgres to the address just checked, so DNS cannot answer differently (SSRF)
        return $source->setDatabaseAddress($this->publicHostname->address($source->getDatabaseHost()));
    }

    /**
     * @throws Exception
     */
    protected function processSource(Document $migration): Source
    {
        $source = $migration->getAttribute('source');
        $destination = $migration->getAttribute('destination');
        [$databaseId, $tableId] = $this->resolveResourceIds($migration);
        $credentials = $migration->getAttribute('credentials');
        $migrationOptions = $migration->getAttribute('options');
        /** @var Database|null $projectDB */
        $projectDB = null;
        $useAppwriteApiSource = false;
        $isDeploymentEndpoint = false;
        $isAppwriteSource = $source === SourceAppwrite::getName();
        $isAppwriteToAppwrite = $isAppwriteSource
            && $destination === DestinationAppwrite::getName();

        if ($isAppwriteSource && empty($credentials['projectId'])) {
            throw new Exception(Exception::MIGRATION_SOURCE_PROJECT_ID_REQUIRED);
        }

        if ($isAppwriteSource) {
            $this->sourceProject = $this->dbForPlatform->getDocument('projects', $credentials['projectId']);

            // Trust DB fast path only when the source URL targets this cluster's host
            // (env-configured or this project's verified custom API domain).
            $sourceHost = parse_url($credentials['endpoint'] ?? '', PHP_URL_HOST);
            $isDeploymentEndpoint = $this->deploymentHostname->isValid($sourceHost);
            $isLocalEndpoint = $isDeploymentEndpoint;

            if (!$isLocalEndpoint && is_string($sourceHost) && !$this->sourceProject->isEmpty()) {
                $isLocalEndpoint = !$this->dbForPlatform->findOne('rules', [
                    Query::equal('domain', [$sourceHost]),
                    Query::equal('type', ['api']),
                    Query::equal('status', [RULE_STATUS_VERIFIED]),
                    Query::equal('projectInternalId', [$this->sourceProject->getSequence()]),
                ])->isEmpty();
            }

            $sourceRegion = $this->sourceProject->getAttribute('region', 'default');
            $destinationRegion = $this->project->getAttribute('region', 'default');

            $isLocalSource = !$this->sourceProject->isEmpty()
                && $isLocalEndpoint
                && (!$isAppwriteToAppwrite || $sourceRegion === $destinationRegion);

            if ($isLocalSource) {
                if ($this->sourceProject->getSequence() !== $this->project->getSequence()) {
                    $this->authenticateSource(
                        $credentials['projectId'],
                        $credentials['apiKey'] ?? '',
                        $migration->getAttribute('resources', []),
                    );
                }

                $projectDB = call_user_func($this->getProjectDB, $this->sourceProject);
            } elseif ($isAppwriteToAppwrite) {
                $useAppwriteApiSource = true;
            } else {
                throw new Exception(Exception::MIGRATION_SOURCE_PROJECT_NOT_FOUND);
            }
        }
        $getDatabasesDB = fn (Document $database): Database =>
                $this->getDatabasesDBForProject($database);
        $queries = [];
        if ($source === SourceAppwrite::getName() && in_array($destination, [DestinationCSV::getName(), DestinationJSON::getName()])) {
            $queries = Query::parseQueries($migrationOptions['queries'] ?? []);
        }

        $migrationSource = match ($source) {
            Firebase::getName() => new Firebase(
                json_decode($credentials['serviceAccount'], true),
            ),
            Supabase::getName() => new Supabase(
                $credentials['endpoint'],
                $credentials['apiKey'],
                // Connect Postgres to the address just checked, so DNS cannot answer differently (SSRF)
                $this->publicHostname->address($credentials['databaseHost']),
                'postgres',
                $credentials['username'],
                $credentials['password'],
                $credentials['port'],
            ),
            NHost::getName() => $this->nhost($credentials),
            SourceAppwrite::getName() => new SourceAppwrite(
                $credentials['projectId'],
                $credentials['endpoint'],
                $credentials['apiKey'],
                $getDatabasesDB,
                $useAppwriteApiSource ? SourceAppwrite::SOURCE_API : SourceAppwrite::SOURCE_DATABASE,
                $projectDB,
                $queries
            ),
            CSV::getName() => CSV::fromResourceIds(
                databaseId: $databaseId,
                tableId: $tableId,
                filePath: $migrationOptions['path'],
                device: $this->deviceForMigrations,
                dbForProject: $this->dbForProject,
                getDatabasesDB: $getDatabasesDB,
            ),
            JSON::getName() => JSON::fromResourceIds(
                databaseId: $databaseId,
                tableId: $tableId,
                filePath: $migrationOptions['path'],
                device: $this->deviceForMigrations,
                dbForProject: $this->dbForProject,
            ),
            default => throw new Exception(Exception::MIGRATION_SOURCE_TYPE_INVALID),
        };

        // This deployment's own hosts may be internal; every other host is held to the
        // addresses the request was checked against, on each connection the source makes.
        if (!$isDeploymentEndpoint) {
            $migrationSource->setDestinations($this->publicHostname->getDestinations());
        }

        $resources = $migration->getAttribute('resources', []);
        $this->sourceReport = $migrationSource->report($resources);

        return $migrationSource;
    }

    /**
     * The database source reads the source project's databases directly, so the submitted
     * key is never presented to the source API. Probe the source API with it first, once per
     * requested database family against that family's own API and scopes, so only a key that
     * can read those resources in that project reaches the database.
     *
     * @param array<string> $resources
     * @throws Exception
     */
    private function authenticateSource(string $projectId, string $key, array $resources): void
    {
        $resources = empty($resources) ? SourceAppwrite::getSupportedResources() : $resources;

        if (!Resource::isSupported(Transfer::GROUP_DATABASES_RESOURCES, $resources)) {
            return;
        }

        $client = (new Client())
            ->setEndpoint('http://' . System::getEnv('_APP_MIGRATION_HOST') . '/v1')
            ->setProject($projectId)
            ->setKey($key)
            ->setConnectTimeout(Target::CONNECT_TIMEOUT)
            ->setTimeout(Target::REQUEST_TIMEOUT);

        try {
            if (\in_array(Resource::TYPE_DATABASE, $resources, true)) {
                $tablesDB = new TablesDB($client);
                $tablesDB->list();

                if (Resource::isSupported([Resource::TYPE_TABLE, Resource::TYPE_COLUMN, Resource::TYPE_INDEX, Resource::TYPE_ROW], $resources)) {
                    $this->probeScope(fn () => $tablesDB->listTables(self::SCOPE_PROBE_ID));
                }

                if (Resource::isSupported(Resource::TYPE_ROW, $resources)) {
                    $this->probeScope(fn () => $tablesDB->listRows(self::SCOPE_PROBE_ID, self::SCOPE_PROBE_ID));
                }
            }

            if (\in_array(Resource::TYPE_DATABASE_DOCUMENTSDB, $resources, true)) {
                $documentsDB = new DocumentsDB($client);
                $documentsDB->list();
                $this->probeCollectionScopes(
                    fn () => $documentsDB->listCollections(self::SCOPE_PROBE_ID),
                    fn () => $documentsDB->listIndexes(self::SCOPE_PROBE_ID, self::SCOPE_PROBE_ID),
                    fn () => $documentsDB->listDocuments(self::SCOPE_PROBE_ID, self::SCOPE_PROBE_ID),
                    $resources,
                );
            }

            if (\in_array(Resource::TYPE_DATABASE_VECTORSDB, $resources, true)) {
                $vectorsDB = new VectorsDB($client);
                $vectorsDB->list();
                $this->probeCollectionScopes(
                    fn () => $vectorsDB->listCollections(self::SCOPE_PROBE_ID),
                    fn () => $vectorsDB->listIndexes(self::SCOPE_PROBE_ID, self::SCOPE_PROBE_ID),
                    fn () => $vectorsDB->listDocuments(self::SCOPE_PROBE_ID, self::SCOPE_PROBE_ID),
                    $resources,
                );
            }
        } catch (AppwriteException $error) {
            // No status means no response came back, which says nothing about the key.
            $type = $error->getCode() === 0
                ? Exception::MIGRATION_PROVIDER_ERROR
                : Exception::MIGRATION_SOURCE_UNAUTHORIZED;

            throw new Exception($type, previous: $error);
        }
    }

    /**
     * @param array<string> $resources
     * @throws AppwriteException
     */
    private function probeCollectionScopes(callable $listCollections, callable $listIndexes, callable $listDocuments, array $resources): void
    {
        if (\array_intersect([Resource::TYPE_COLLECTION, Resource::TYPE_ATTRIBUTE, Resource::TYPE_INDEX, Resource::TYPE_DOCUMENT], $resources) !== []) {
            $this->probeScope($listCollections);
        }

        if (\in_array(Resource::TYPE_INDEX, $resources, true)) {
            $this->probeScope($listIndexes);
        }

        if (\in_array(Resource::TYPE_DOCUMENT, $resources, true)) {
            $this->probeScope($listDocuments);
        }
    }

    /**
     * The probe database never exists, so reaching its lookup means the key passed the scope check.
     *
     * @throws AppwriteException
     */
    private function probeScope(callable $probe): void
    {
        try {
            $probe();
        } catch (AppwriteException $error) {
            if ($error->getType() !== Exception::DATABASE_NOT_FOUND) {
                throw $error;
            }
        }
    }

    /**
     * @throws Exception
     */
    protected function processDestination(Document $migration): Destination
    {
        $destination = $migration->getAttribute('destination');
        $options = $migration->getAttribute('options', []);
        $credentials = $migration->getAttribute('credentials');
        [$databaseId, $tableId] = $this->resolveResourceIds($migration);

        return match ($destination) {
            DestinationAppwrite::getName() => new DestinationAppwrite(
                $this->project->getId(),
                $credentials['destinationEndpoint'],
                $credentials['destinationApiKey'],
                $this->dbForProject,
                $this->getDatabasesDB,
                Config::getParam('collections', [])['databases']['collections'],
                $this->dbForPlatform,
                $this->project->getSequence(),
                OnDuplicate::tryFrom($options['onDuplicate'] ?? '') ?? OnDuplicate::Fail,
                $this->resolveDestinationDatabaseDsn(...),
                scopes: $this->getGrant($migration),
            ),
            DestinationCSV::getName() => DestinationCSV::fromResourceIds(
                deviceForFiles: $this->deviceForFiles,
                databaseId: $databaseId,
                tableId: $tableId,
                directory: $options['bucketId'],
                filename: $migration->getId(),
                allowedColumns: $options['columns'],
                delimiter: $options['delimiter'],
                enclosure: $options['enclosure'],
                escape: $options['escape'],
                includeHeaders: $options['header'],
            ),
            DestinationJSON::getName() => DestinationJSON::fromResourceIds(
                deviceForFiles: $this->deviceForFiles,
                databaseId: $databaseId,
                tableId: $tableId,
                directory: $options['bucketId'] ?? 'default',
                filename: $migration->getId(),
                allowedColumns: $options['columns'] ?? [],
            ),
            default => throw new Exception(Exception::MIGRATION_DESTINATION_TYPE_INVALID),
        };
    }

    /**
     * Legacy / tablesdb databases route to the destination project's DSN (same as a fresh
     * Databases create), while documentsdb / vectorsdb keep the source DSN — the dedicated-DB
     * backfill that would re-point them is not run during migrations.
     */
    private function resolveDestinationDatabaseDsn(ResourceDatabase $resource): string
    {
        return match ($resource->getType()) {
            DATABASE_TYPE_DOCUMENTSDB, DATABASE_TYPE_VECTORSDB => (string) $resource->getDatabase(),
            default => (string) $this->project->getAttribute('database', ''),
        };
    }

    /**
     * @throws AuthorizationException
     * @throws Structure
     * @throws Conflict
     * @throws \Utopia\Database\Exception
     * @throws Exception
     */
    protected function updateMigrationDocument(Document $migration, Document $project, Realtime $queueForRealtime): Document
    {
        $queueForRealtime
            ->setProject($project)
            ->setSubscribers(['console'])
            ->setEvent('migrations.[migrationId].update')
            ->setParam('migrationId', $migration->getId())
            ->setPayload($migration->getArrayCopy(), sensitive: ['credentials'])
            ->trigger();

        return $this->dbForProject->updateDocument(
            'migrations',
            $migration->getId(),
            $migration
        );
    }

    /**
     * @return array<string>
     */
    protected function getAPIKeyScopes(): array
    {
        // Every project scope, so migrated functions and sites can keep theirs
        return \array_keys(Config::getParam('projectScopes', []));
    }

    /**
     * Scopes the migration may act with: those of the key that created it, or null for a console
     * session. A migration with no recorded grant predates grants and gets none until retried.
     *
     * @return array<string>|null
     */
    protected function getGrant(Document $migration): ?array
    {
        $options = $migration->getAttribute('options', []);

        return \array_key_exists('scopes', $options) ? $options['scopes'] : [];
    }

    /**
     * @throws Exception
     */
    protected function generateAPIKey(Document $project, Document $migration): string
    {
        $scopes = $this->getAPIKeyScopes();
        $grant = $this->getGrant($migration);
        if ($grant !== null) {
            $scopes = \array_values(\array_intersect($scopes, $grant));
        }

        $jwt = new JWT(SigningKey::current(), 'HS256', 86400, 0);

        $apiKey = $jwt->encode([
            Key::PURPOSE_CLAIM => Key::PURPOSE,
            'projectId' => $project->getId(),
            'projectSequence' => $project->getSequence(),
            'disabledMetrics' => [
                METRIC_DATABASES_OPERATIONS_READS,
                METRIC_DATABASES_OPERATIONS_WRITES,
                METRIC_DATABASES_OPERATIONS_READS_DOCUMENTSDB,
                METRIC_DATABASES_OPERATIONS_WRITES_DOCUMENTSDB,
                METRIC_DATABASES_OPERATIONS_READS_VECTORSDB,
                METRIC_DATABASES_OPERATIONS_WRITES_VECTORSDB,
                METRIC_NETWORK_REQUESTS,
                METRIC_NETWORK_INBOUND,
                METRIC_NETWORK_OUTBOUND,
            ],
            'scopes' => $scopes,
        ]);

        return API_KEY_EPHEMERAL . '_' . $apiKey;
    }

    /**
     * @throws AuthorizationException
     * @throws Conflict
     * @throws Restricted
     * @throws Structure
     * @throws \Utopia\Database\Exception
     * @throws Exception
     */
    protected function processMigration(
        Document $migration,
        Realtime $queueForRealtime,
        MailPublisher $publisherForMails,
        Context $usage,
        UsagePublisher $publisherForUsage,
        array $platform,
        Authorization $authorization,
    ): void {
        $project = $this->project;

        $tempAPIKey = $this->generateAPIKey($project, $migration);

        $transfer = $source = $destination = null;
        $caughtError = null;

        try {
            $host = System::getEnv('_APP_MIGRATION_HOST');
            if (empty($host)) {
                throw new \Exception('_APP_MIGRATION_HOST is not set');
            }

            $endpoint = 'http://' . $host . '/v1';

            $credentials = $migration->getAttribute('credentials', []);

            if ($migration->getAttribute('source') === SourceAppwrite::getName()) {
                $credentials['projectId'] = $credentials['projectId'] ?? $project->getId();
                $credentials['apiKey'] = $credentials['apiKey'] ?? $tempAPIKey;
                $credentials['endpoint'] = $credentials['endpoint'] ?? $endpoint;
            }

            if ($migration->getAttribute('destination') === DestinationAppwrite::getName()) {
                $credentials['destinationApiKey'] = $tempAPIKey;
                $credentials['destinationEndpoint'] = $endpoint;
            }

            $migration->setAttribute('credentials', $credentials);

            $migration->setAttribute('stage', 'processing');
            $migration->setAttribute('status', 'processing');
            $this->updateMigrationDocument($migration, $project, $queueForRealtime);

            $source = $this->processSource($migration);
            $destination = $this->processDestination($migration);

            if ($destination instanceof DestinationAppwrite) {
                $stages = RuntimeStages::current();
                $now = new \DateTimeImmutable();
                $enabled = Config::getParam('runtimes-enabled');
                $destination->setRuntimes(
                    $stages->replacements(Config::getParam('runtimes'), $enabled['functions'], $now),
                    $stages->replacements(Config::getParam('runtimes'), $enabled['sites'], $now),
                );
            }

            $transfer = new Transfer(
                $source,
                $destination
            );

            /** Start Transfer */
            if (empty($source->getErrors())) {
                $migration->setAttribute('stage', 'migrating');
                $this->updateMigrationDocument($migration, $project, $queueForRealtime);

                $context = $this->resolveResourceContext($migration);
                $transfer->runWithResourceSelector(
                    $migration->getAttribute('resources'),
                    function ($resources) use ($migration, $transfer, $project, $queueForRealtime) {
                        $migration->setAttribute('resourceData', json_encode($transfer->getCache()));
                        $migration->setAttribute('statusCounters', json_encode($transfer->getStatusCounters()));
                        $this->updateMigrationDocument($migration, $project, $queueForRealtime);
                    },
                    resourceId: $context['resourceId'],
                    resourceInternalId: $context['resourceInternalId'],
                    resourceType: $context['resourceType'],
                    parentResourceId: $context['parentResourceId'],
                    parentResourceInternalId: $context['parentResourceInternalId'],
                    parentResourceType: $context['parentResourceType'],
                );

                $destination->shutdown();
                $source->shutdown();
            }

            $sourceErrors = $source->getErrors();
            $destinationErrors = $destination->getErrors();

            if (!empty($sourceErrors) || ! empty($destinationErrors)) {
                $migration->setAttribute('status', 'failed');
                $migration->setAttribute('stage', 'finished');
                return;
            }

            $destinationType = $migration->getAttribute('destination');
            $export = $destinationType === DestinationCSV::getName() || $destinationType === DestinationJSON::getName();

            // An export destination succeeds once its file row exists, inside handleDataExportComplete().
            if (!$export) {
                $destination->success();
            }
            $source->success();

            if ($export) {
                $this->handleDataExportComplete($project, $migration, $destination, $publisherForMails, $queueForRealtime, $platform, $authorization);
            }

            $migration->setAttribute('status', 'completed');
            $migration->setAttribute('stage', 'finished');
        } catch (\Throwable $th) {
            Console::error('Message: ' . $th->getMessage());
            Console::error('File: ' . $th->getFile());
            Console::error('Line: ' . $th->getLine());
            Console::error($th->getTraceAsString());

            // Sources wrap what failed; the innermost cause names the request that failed.
            for ($previous = $th->getPrevious(); $previous !== null; $previous = $previous->getPrevious()) {
                Console::error('Caused by: ' . $previous::class . ': ' . $previous->getMessage());
                Console::error('File: ' . $previous->getFile() . ':' . $previous->getLine());
                Console::error($previous->getTraceAsString());
            }

            $migration->setAttribute('status', 'failed');
            $migration->setAttribute('stage', 'finished');

            $caughtError = $th;

            // Mirror general.php's HTTP-error pattern: typed AppwriteException uses its
            // registry-driven isPublishable() flag; library-thrown Migration\Exception is
            // always user-facing; anything else is unknown and recorded as a warning.
            if ($th instanceof Exception) {
                $publish = $th->isPublishable();
            } elseif ($th instanceof MigrationException) {
                $publish = false;
            } else {
                $publish = true;
            }

            if ($publish) {
                Span::add('warning.message', $th->getMessage());
                Span::add('warning.code', $th->getCode());
                Span::add('migration.id', $migration->getId());
                Span::add('migration.source', (string) $migration->getAttribute('source', ''));
                Span::add('migration.destination', (string) $migration->getAttribute('destination', ''));

                // Include source identifiers for Appwrite sources to make warning spans
                // self-debuggable. Never include the apiKey or any other secret.
                if ($migration->getAttribute('source') === SourceAppwrite::getName()) {
                    Span::add('migration.source_project_id', (string) ($migration->getAttribute('credentials', [])['projectId'] ?? ''));
                    Span::add('migration.source_endpoint', (string) ($migration->getAttribute('credentials', [])['endpoint'] ?? ''));
                }
            }
        } finally {
            try {
                $sourceErrors = $source?->getErrors() ?? [];
                $destinationErrors = $destination?->getErrors() ?? [];

                if ($caughtError !== null) {
                    if ($caughtError instanceof MigrationException) {
                        // library-thrown, message constructed by us
                        $bubbled = $caughtError;
                    } elseif ($caughtError instanceof Exception) {
                        // typed AppwriteException — message comes from the curated registry
                        $bubbled = new MigrationException(
                            resourceName: '',
                            resourceGroup: '',
                            message: $caughtError->getMessage(),
                            code: $caughtError->getCode(),
                            previous: $caughtError,
                        );
                    } else {
                        // unknown throwable — raw message may embed internal hostnames,
                        // DSNs, tokens, etc. Replace with a generic user-facing string;
                        // the original is preserved on `previous:` for Sentry.
                        $bubbled = new MigrationException(
                            resourceName: '',
                            resourceGroup: '',
                            message: 'Migration failed due to an unexpected error.',
                            code: $caughtError->getCode() ?: 500,
                            previous: $caughtError,
                        );
                    }
                    $destinationErrors[] = $bubbled;
                }

                $migration->setAttribute('errors', $this->sanitizeErrors(
                    $sourceErrors,
                    $destinationErrors,
                ));

                if ($migration->getAttribute('status', '') === 'failed') {
                    Console::error('Migration(' . $migration->getSequence() . ':' . $migration->getId() . ') failed, Project(' . $this->project->getSequence() . ':' . $this->project->getId() . ')');

                    try {
                        $source?->error();
                    } catch (\Throwable $error) {
                        Console::error('Source failure hook threw: ' . $error->getMessage());
                    }

                    try {
                        $destination?->error();
                    } catch (\Throwable $error) {
                        Console::error('Destination failure hook threw: ' . $error->getMessage());
                    }
                }

                $this->updateMigrationDocument($migration, $project, $queueForRealtime);

            } finally {
                $source?->cleanup();
                $destination?->cleanup();

                $transfer = null;
                $source = null;
                $destination = null;
            }
        }
    }

    protected function getDatabasesDBForProject(Document $database)
    {
        if (isset($this->sourceProject) && ! $this->sourceProject->isEmpty()) {
            return ($this->getDatabasesDB)($database, $this->sourceProject);
        }

        return ($this->getDatabasesDB)($database);
    }

    /** @return array{0: string, 1: string} */
    protected function resolveResourceIds(Document $migration): array
    {
        $context = $this->resolveResourceContext($migration);

        if ($context['parentResourceId'] !== '') {
            return [$context['parentResourceId'], $context['resourceId']];
        }

        return [$context['resourceId'], ''];
    }

    /**
     * @return array{resourceId: string, resourceInternalId: string, resourceType: string, parentResourceId: string, parentResourceInternalId: string, parentResourceType: string}
     */
    protected function resolveResourceContext(Document $migration): array
    {
        $context = [
            'resourceId' => (string) $migration->getAttribute('resourceId', ''),
            'resourceInternalId' => (string) $migration->getAttribute('resourceInternalId', ''),
            'resourceType' => (string) $migration->getAttribute('resourceType', ''),
            'parentResourceId' => (string) $migration->getAttribute('parentResourceId', ''),
            'parentResourceInternalId' => (string) $migration->getAttribute('parentResourceInternalId', ''),
            'parentResourceType' => (string) $migration->getAttribute('parentResourceType', ''),
        ];

        if (
            $context['parentResourceId'] === ''
            && \array_key_exists($context['resourceType'], Resource::DATABASE_TYPE_RESOURCE_MAP)
            && \str_contains($context['resourceId'], ':')
        ) {
            [$context['parentResourceId'], $context['resourceId']] = \explode(':', $context['resourceId'], 2);
            $context['parentResourceType'] = $context['resourceType'];
            $context['resourceType'] = Resource::TYPE_COLLECTION;
        }

        return $context;
    }

    /**
     * Handle actions to be performed when a CSV export migration is successfully completed
     *
     * @param Document $project
     * @param Document $migration
     * @param Destination $destination
     * @param MailPublisher $publisherForMails
     * @param Realtime $queueForRealtime
     * @param array $platform
     * @param Authorization $authorization
     * @return void
     */
    protected function handleDataExportComplete(
        Document $project,
        Document $migration,
        Destination $destination,
        MailPublisher $publisherForMails,
        Realtime $queueForRealtime,
        array $platform,
        Authorization $authorization,
    ): void {
        $options = $migration->getAttribute('options', []);
        $bucketId = 'default'; // Always use platform default bucket
        $filename = $options['filename'] ?? 'export_' . \time();
        $user = $this->resolveExportUser($migration);

        $bucket = $this->dbForPlatform->getDocument('buckets', $bucketId);
        if ($bucket->isEmpty()) {
            throw new \Exception('Bucket not found');
        }

        $extension = $migration->getAttribute('destination') === DestinationJSON::getName() ? '.json' : '.csv';
        $path = $this->deviceForFiles->getPath($bucketId . '/' . $migration->getId() . $extension);
        $size = $this->deviceForFiles->getFileSize($path);
        $mime = $this->deviceForFiles->getFileMimeType($path);
        $hash = $this->deviceForFiles->getFileHash($path);
        $algorithm = Compression::NONE;
        $fileId = Id::unique();

        $sizeMB = \round($size / (1000 * 1000), 2);

        $planFileSize = empty($this->plan['fileSize'])
            ? PHP_INT_MAX
            : $this->plan['fileSize'];

        if ($sizeMB > $planFileSize) {
            try {
                $this->deviceForFiles->delete($path);
            } finally {
                $message = "Export file size {$sizeMB}MB exceeds your plan limit.";

                $errors = $migration->getAttribute('errors', []);
                $errors[] = json_encode(['code' => 0, 'message' => $message]);
                $migration->setAttribute('errors', $errors);
                $migration = $this->updateMigrationDocument($migration, $project, $queueForRealtime);

                $this->notifyExport(
                    migration: $migration,
                    success: false,
                    project: $project,
                    user: $user,
                    options: $options,
                    publisherForMails: $publisherForMails,
                    platform: $platform,
                    exportType: $migration->getAttribute('destination') === DestinationJSON::getName() ? 'JSON' : 'CSV',
                    sizeMB: $sizeMB
                );

                throw new \Exception($message);
            }
        }

        $permissions = [];
        if (!$user->isEmpty()) {
            $permissions[] = Permission::read(Role::user($user->getId()));
        }

        $file = $this->dbForPlatform->createDocument('bucket_' . $bucket->getSequence(), new Document([
            '$id' => $fileId,
            '$permissions' => $permissions,
            'bucketId' => $bucket->getId(),
            'bucketInternalId' => $bucket->getSequence(),
            'name' => $filename,
            'path' => $path,
            'signature' => $hash,
            'mimeType' => $mime,
            'sizeOriginal' => $size,
            'sizeActual' => $size,
            'algorithm' => $algorithm,
            'comment' => '',
            'chunksTotal' => 1,
            'chunksUploaded' => 1,
            'openSSLVersion' => null,
            'openSSLCipher' => null,
            'openSSLTag' => null,
            'openSSLIV' => null,
            'search' => \implode(' ', [$fileId, $filename]),
            // Imports read internal files only from the project that exported them
            'metadata' => ['content_type' => $mime, 'projectInternalId' => $project->getSequence()],
        ]));

        Console::info("Created file document in bucket: $fileId");

        // The file row owns the file now: a later failure must not delete it from under the row.
        $destination->success();

        // The link is emailed, so it lives as long as the file itself does.
        $encoder = new JWT(SigningKey::current(), 'HS256', DATA_EXPORT_RETENTION, 0);
        $jwt = $encoder->encode([
            'resourceType' => TOKENS_RESOURCE_TYPE_FILES,
            'projectId' => 'console',
            'bucketId' => $bucket->getId(),
            'fileId' => $file->getId(),
            'bucketInternalId' => (string) $bucket->getSequence(),
            'fileInternalId' => (string) $file->getSequence(),
        ]);

        // Generate download URL with stateless resource token
        $endpoint = System::getEnv('_APP_DOMAIN', '');
        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS', 'disabled') === 'enabled' ? 'https' : 'http';

        $downloadUrl = "{$protocol}://{$endpoint}/v1/storage/buckets/{$bucketId}/files/{$fileId}/download?project=console&token={$jwt}";

        $options['downloadUrl'] = $downloadUrl;
        $migration->setAttribute('options', $options);
        $this->updateMigrationDocument($migration, $project, $queueForRealtime);

        $this->notifyExport(
            migration: $migration,
            success: true,
            project: $project,
            user: $user,
            options: $options,
            publisherForMails: $publisherForMails,
            platform: $platform,
            exportType: $migration->getAttribute('destination') === DestinationJSON::getName() ? 'JSON' : 'CSV',
            downloadUrl: $downloadUrl
        );
    }

    protected function resolveExportUser(Document $migration): Document
    {
        $userInternalId = $migration->getAttribute('options', [])['userInternalId'] ?? null;
        if (\is_string($userInternalId) && \ctype_digit($userInternalId)) {
            $userInternalId = (int) $userInternalId;
        }

        if ($userInternalId === null || $userInternalId === '') {
            Console::warning('Finalizing export without a user permission for migration ' . $migration->getId() . ': no initiating user.');
            return new Document([]);
        }

        $valid = \is_string($userInternalId) || (\is_int($userInternalId) && $userInternalId > 0);
        if (!$valid) {
            Console::error('Invalid initiating user sequence for export migration. Migration: ' . $migration->getId());
            Span::add('warning.message', 'Invalid initiating user sequence for export migration.');
            Span::add('warning.code', 0);
            Span::add('migration.id', $migration->getId());
            Span::add('migration.source', (string) $migration->getAttribute('source', ''));
            Span::add('migration.destination', (string) $migration->getAttribute('destination', ''));
            return new Document([]);
        }

        $user = $this->dbForPlatform->findOne('users', [
            Query::equal('$sequence', [$userInternalId])
        ]);

        if ($user->isEmpty()) {
            Console::error('Initiating user not found for export migration. Migration: ' . $migration->getId());
            Span::add('warning.message', 'Initiating user not found for export migration.');
            Span::add('warning.code', 0);
            Span::add('migration.id', $migration->getId());
            Span::add('migration.source', (string) $migration->getAttribute('source', ''));
            Span::add('migration.destination', (string) $migration->getAttribute('destination', ''));
        }

        return $user;
    }

    protected function notifyExport(
        Document $migration,
        bool $success,
        Document $project,
        Document $user,
        array $options,
        MailPublisher $publisherForMails,
        array $platform,
        string $exportType = 'CSV',
        string $downloadUrl = '',
        float $sizeMB = 0.0,
    ): void {
        try {
            $this->sendExportEmail(
                success: $success,
                project: $project,
                user: $user,
                options: $options,
                publisherForMails: $publisherForMails,
                platform: $platform,
                exportType: $exportType,
                downloadUrl: $downloadUrl,
                sizeMB: $sizeMB,
            );
        } catch (\Throwable $error) {
            Console::error('Failed to send the export notification for migration ' . $migration->getId() . ': ' . $error->getMessage());
            Span::add('warning.message', $error->getMessage());
            Span::add('warning.code', $error->getCode());
            Span::add('migration.id', $migration->getId());
            Span::add('migration.source', (string) $migration->getAttribute('source', ''));
            Span::add('migration.destination', (string) $migration->getAttribute('destination', ''));
        }
    }

    /**
     * Send CSV export notification email
     *
     * @param bool $success Whether the export was successful
     * @param Document $project
     * @param Document $user The user who triggered the operation
     * @param array $options Migration options
     * @param MailPublisher $publisherForMails
     * @param array $platform
     * @param string $downloadUrl Download URL for successful exports
     * @param float $sizeMB File size in MB for failed exports
     * @return void
     * @throws \Exception
     */
    protected function sendExportEmail(
        bool $success,
        Document $project,
        Document $user,
        array $options,
        MailPublisher $publisherForMails,
        array $platform,
        string $exportType = 'CSV',
        string $downloadUrl = '',
        float $sizeMB = 0.0,
    ): void {
        if (!($options['notify'] ?? false)) {
            return;
        }

        if ($user->isEmpty()) {
            Console::warning("User not found for CSV export notification: {$user->getSequence()}");
            return;
        }

        $locale = new Locale(System::getEnv('_APP_LOCALE', 'en'));
        $locale->setFallback('en');

        $emailType = $success
            ? 'success'
            : 'failure';

        // Get localized email content — replace {{type}} with export format (CSV/JSON)
        $subject = \str_replace('{{type}}', $exportType, $locale->getText("emails.dataExport.{$emailType}.subject"));
        $preview = \str_replace('{{type}}', $exportType, $locale->getText("emails.dataExport.{$emailType}.preview"));
        $hello = $locale->getText("emails.dataExport.{$emailType}.hello");
        $body = $locale->getText("emails.dataExport.{$emailType}.body");
        $footer = $locale->getText("emails.dataExport.{$emailType}.footer");
        $thanks = $locale->getText("emails.dataExport.{$emailType}.thanks");
        $signature = $locale->getText("emails.dataExport.{$emailType}.signature");
        $buttonText = $success ? $locale->getText("emails.dataExport.{$emailType}.buttonText") : '';

        // Build email body using appropriate template
        $templatePath = $success
            ? __DIR__ . '/../../../../app/config/locale/templates/email-inner-base.tpl'
            : __DIR__ . '/../../../../app/config/locale/templates/email-export-failed.tpl';

        $message = Template::fromFile($templatePath)
            ->setParam('{{body}}', $body, escapeHtml: false)
            ->setParam('{{hello}}', $hello)
            ->setParam('{{footer}}', $footer)
            ->setParam('{{thanks}}', $thanks)
            ->setParam('{{signature}}', $signature);

        if ($success) {
            $message
                ->setParam('{{buttonText}}', $buttonText)
                ->setParam('{{redirect}}', $downloadUrl);
        }

        $emailBody = $message->render();

        $emailVariables = [
            'direction' => $locale->getText('settings.direction'),
            'logoUrl' => $platform['logoUrl'],
            'accentColor' => $platform['accentColor'],
            'twitter' => $platform['twitterUrl'],
            'discord' => $platform['discordUrl'],
            'github' => $platform['githubUrl'],
            'terms' => $platform['termsUrl'],
            'privacy' => $platform['privacyUrl'],
            'platform' => $platform['platformName'],
            'type' => $exportType,
            'project' => $project->getAttribute('name'),
            'user' => $user->getAttribute('name', $user->getAttribute('email')),
            'size' => $success ? '' : (string) $sizeMB,
        ];

        $publisherForMails->enqueue(new MailMessage(
            project: $project,
            recipient: $user->getAttribute('email'),
            name: $user->getAttribute('name', $user->getAttribute('email')),
            subject: $subject,
            template: MAIL_TEMPLATE_DATA_EXPORT,
            bodyTemplate: __DIR__ . '/../../../../app/config/locale/templates/email-base-styled.tpl',
            body: $emailBody,
            preview: $preview,
            variables: $emailVariables,
            customMailOptions: ['senderName' => $platform['emailSenderName']],
            platform: $platform,
        ));

        Console::info("CSV export {$emailType} notification email sent to " . $user->getAttribute('email'));
    }

    /**
     * Sanitize migration errors, removing sensitive information like stack traces
     *
     * @param array $sourceErrors
     * @param array $destinationErrors
     * @return array
     */
    protected function sanitizeErrors(
        array $sourceErrors,
        array $destinationErrors,
    ): array {
        $errors = [];
        foreach ([...$sourceErrors, ...$destinationErrors] as $error) {
            $encoded = \json_decode(\json_encode($error), true);
            if (\is_array($encoded)) {
                if (isset($encoded['trace'])) {
                    unset($encoded['trace']);
                }
                $errors[] = \json_encode($encoded);
            } else {
                $errors[] = \json_encode($error);
            }
        }

        return $errors;
    }
}

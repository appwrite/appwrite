<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Project;

use Appwrite\Extend\Exception;
use Appwrite\Tests\Async;
use CURLFile;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;
use Utopia\Audit\Query as AuditQuery;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\Storage\Device;
use Utopia\System\System;

final class ProjectConsoleClientTest extends Scope
{
    use ProjectBase;
    use ProjectCustom;
    use SideConsole;
    use Async;

    public function testDeleteProject(): void
    {
        $team = $this->createTeam('Delete Project Team');
        $project = $this->createProject($team['body']['$id'], 'Delete Project');

        $response = $this->client->call(Client::METHOD_DELETE, '/project', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['body']['$id'],
        ], $this->getHeaders()));

        $this->assertSame(204, $response['headers']['status-code']);

        $getProject = $this->getConsoleProject($project['body']['$id']);

        $this->assertSame(404, $getProject['headers']['status-code']);
    }

    public function testDeleteProjectUsingKey(): void
    {
        $team = $this->createTeam('Delete Project Key Team');
        $project = $this->createProject($team['body']['$id'], 'Delete Project Using Key');
        $apiKey = $this->createProjectKey($project['body']['$id'], ['project.write']);

        $response = $this->client->call(Client::METHOD_DELETE, '/project', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['body']['$id'],
            'x-appwrite-key' => $apiKey,
        ]);

        $this->assertSame(204, $response['headers']['status-code']);

        $getProject = $this->getConsoleProject($project['body']['$id']);

        $this->assertSame(404, $getProject['headers']['status-code']);
    }

    #[Group('s3')]
    public function testDeleteProjectStorage(): void
    {
        $team = $this->createTeam('Delete Project Storage Team');
        $project = $this->createProject($team['body']['$id'], 'Delete Project Storage');
        $projectId = $project['body']['$id'];
        $headers = [
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->createProjectKey($projectId, [
                'buckets.write',
                'files.write',
                'functions.read',
                'functions.write',
            ]),
        ];

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            ...$headers,
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Delete Project Storage',
        ]);

        $this->assertSame(201, $bucket['headers']['status-code']);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', [
            'content-type' => 'multipart/form-data',
            ...$headers,
        ], [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);

        $this->assertSame(201, $file['headers']['status-code']);

        $function = $this->client->call(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            ...$headers,
        ], [
            'functionId' => Id::unique(),
            'name' => 'Delete Project Storage',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
        ]);

        $this->assertSame(201, $function['headers']['status-code']);

        $functionId = $function['body']['$id'];
        $code = \sys_get_temp_dir() . '/appwrite-function-' . Id::unique() . '.tar.gz';
        $stdout = '';
        $stderr = '';

        try {
            $tar = new Command('tar')
                ->flag('-czf')
                ->argument($code)
                ->option('-C', realpath(__DIR__ . '/../../../resources/functions/basic'))
                ->argument('.');

            $this->assertSame(0, Console::execute($tar, '', $stdout, $stderr), $stderr);

            $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', [
                'content-type' => 'multipart/form-data',
                ...$headers,
            ], [
                'code' => new CURLFile($code, 'application/x-gzip', 'code.tar.gz'),
                'activate' => true,
            ]);
        } finally {
            if (\is_file($code)) {
                \unlink($code);
            }
        }

        $this->assertSame(202, $deployment['headers']['status-code'], \json_encode($deployment['body']));

        $deploymentId = $deployment['body']['$id'];

        // Let the build finish so nothing writes into the project's storage while it is deleted.
        $this->assertEventually(function () use ($functionId, $deploymentId, $headers): void {
            $deployment = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, [
                'content-type' => 'application/json',
                ...$headers,
            ]);

            $this->assertSame(200, $deployment['headers']['status-code']);
            $this->assertSame('ready', $deployment['body']['status']);
        }, 120000, 1000);

        $uploads = getDevice(APP_STORAGE_UPLOADS . '/app-' . $projectId);
        $functions = getDevice(APP_STORAGE_FUNCTIONS . '/app-' . $projectId);
        $builds = getDevice(APP_STORAGE_BUILDS . '/app-' . $projectId);
        $stored = fn (Device $device): array => $device->listFiles($device->getRoot() . '/', 1)->files;

        $this->assertNotEmpty($stored($uploads), 'The uploaded file is not visible under ' . $uploads->getRoot());
        $this->assertNotEmpty($stored($functions), 'The deployment code is not visible under ' . $functions->getRoot());
        $this->assertNotEmpty($stored($builds), 'The build output is not visible under ' . $builds->getRoot());

        $response = $this->client->call(Client::METHOD_DELETE, '/project', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertSame(204, $response['headers']['status-code']);

        $this->assertEventually(function () use ($uploads, $functions, $builds, $stored): void {
            $this->assertSame([], $stored($uploads), 'Files remain under ' . $uploads->getRoot());
            $this->assertSame([], $stored($functions), 'Deployments remain under ' . $functions->getRoot());
            $this->assertSame([], $stored($builds), 'Builds remain under ' . $builds->getRoot());
        }, 120000, 1000);
    }

    public function testGetProject(): void
    {
        $team = $this->createTeam('Get Project Team');
        $project = $this->createProject($team['body']['$id'], 'Get Project');

        $response = $this->client->call(Client::METHOD_GET, '/project', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['body']['$id'],
        ], $this->getHeaders()));

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($project['body']['$id'], $response['body']['$id']);
        $this->assertNotEmpty($response['body']['$createdAt']);
        $this->assertNotEmpty($response['body']['$updatedAt']);
        $this->assertSame('Get Project', $response['body']['name']);
        $this->assertSame($team['body']['$id'], $response['body']['teamId']);
        $this->assertSame('active', $response['body']['status']);

        // Auth methods
        $this->assertIsArray($response['body']['authMethods']);
        $this->assertNotEmpty($response['body']['authMethods']);
        foreach ($response['body']['authMethods'] as $authMethod) {
            $this->assertArrayHasKey('$id', $authMethod);
            $this->assertArrayHasKey('enabled', $authMethod);
            $this->assertIsBool($authMethod['enabled']);
        }

        // Services
        $this->assertIsArray($response['body']['services']);
        $this->assertNotEmpty($response['body']['services']);
        foreach ($response['body']['services'] as $service) {
            $this->assertArrayHasKey('$id', $service);
            $this->assertArrayHasKey('enabled', $service);
            $this->assertIsBool($service['enabled']);
        }

        // Protocols
        $this->assertIsArray($response['body']['protocols']);
        $this->assertNotEmpty($response['body']['protocols']);
        foreach ($response['body']['protocols'] as $protocol) {
            $this->assertArrayHasKey('$id', $protocol);
            $this->assertArrayHasKey('enabled', $protocol);
            $this->assertIsBool($protocol['enabled']);
        }

        // SMTP defaults
        $this->assertFalse($response['body']['smtpEnabled']);
        $this->assertSame('', $response['body']['smtpSenderEmail']);
        $this->assertSame('', $response['body']['smtpSenderName']);
        $this->assertSame('', $response['body']['smtpReplyToEmail']);
        $this->assertSame('', $response['body']['smtpReplyToName']);
        $this->assertSame('', $response['body']['smtpHost']);
        $this->assertSame(0, $response['body']['smtpPort']);
        $this->assertSame('', $response['body']['smtpUsername']);
        $this->assertSame('', $response['body']['smtpPassword']);
        $this->assertSame('', $response['body']['smtpSecure']);

        // Other fields
        $this->assertIsArray($response['body']['labels']);
        $this->assertIsArray($response['body']['prefs']);
        $this->assertEmpty($response['body']['prefs']);
        $this->assertSame(0, $response['body']['pingCount']);
        $this->assertSame('', $response['body']['pingedAt']);

        // Ensure old flattened fields are not present
        $this->assertArrayNotHasKey('description', $response['body']);
        $this->assertArrayNotHasKey('logo', $response['body']);
        $this->assertArrayNotHasKey('url', $response['body']);
        $this->assertArrayNotHasKey('authDuration', $response['body']);
        $this->assertArrayNotHasKey('authLimit', $response['body']);
        $this->assertArrayNotHasKey('authSessionsLimit', $response['body']);
        $this->assertArrayNotHasKey('authPasswordHistory', $response['body']);
        $this->assertArrayNotHasKey('authPasswordStrengthMin', $response['body']);
        $this->assertArrayNotHasKey('authPasswordStrengthRequireUppercase', $response['body']);
        $this->assertArrayNotHasKey('authPasswordStrengthRequireLowercase', $response['body']);
        $this->assertArrayNotHasKey('authPasswordStrengthRequireNumber', $response['body']);
        $this->assertArrayNotHasKey('authPasswordStrengthRequireSpecialChar', $response['body']);
        $this->assertArrayNotHasKey('authPasswordDictionary', $response['body']);
        $this->assertArrayNotHasKey('authPersonalDataCheck', $response['body']);
        $this->assertArrayNotHasKey('authDisposableEmails', $response['body']);
        $this->assertArrayNotHasKey('authCanonicalEmails', $response['body']);
        $this->assertArrayNotHasKey('authFreeEmails', $response['body']);
        $this->assertArrayNotHasKey('oAuthProviders', $response['body']);
        $this->assertArrayNotHasKey('platforms', $response['body']);
        $this->assertArrayNotHasKey('webhooks', $response['body']);
        $this->assertArrayNotHasKey('keys', $response['body']);
    }

    protected function createTeam(string $name): array
    {
        $response = $this->createTeamFixture($this->getConsoleSessionHeaders(), [
            'teamId' => Id::unique(),
            'name' => $name,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($name, $response['body']['name']);
        $this->assertNotEmpty($response['body']['$id']);

        return $response;
    }

    protected function createProject(string $teamId, string $name): array
    {
        $response = $this->client->call(Client::METHOD_POST, '/projects', $this->getConsoleSessionHeaders(), [
            'projectId' => Id::unique(),
            'region' => System::getEnv('_APP_REGION', 'default'),
            'name' => $name,
            'teamId' => $teamId,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($name, $response['body']['name']);
        $this->assertNotEmpty($response['body']['$id']);

        return $response;
    }

    protected function createProjectKey(string $projectId, array $scopes): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/projects/' . $projectId . '/keys', $this->getConsoleSessionHeaders(), [
            'keyId' => Id::unique(),
            'name' => 'Delete Project Key',
            'scopes' => $scopes,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['secret']);

        return $response['body']['secret'];
    }

    protected function getConsoleProject(string $projectId): array
    {
        return $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, $this->getConsoleSessionHeaders());
    }

    protected function getConsoleSessionHeaders(): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];
    }

    public function testCreateSMTPTestAudit(): void
    {
        // Audit events are only published and queryable (via /activities/events)
        // in the cloud edition; the self-hosted publisher is a no-op.
        if (System::getEnv('_APP_EDITION', 'self-hosted') === 'self-hosted') {
            $this->markTestSkipped('Audit events are only recorded in the cloud edition.');
        }

        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $response = $this->client->call(Client::METHOD_POST, '/project/smtp/tests', $headers, [
            'emails' => ['audit-smtp-' . \uniqid() . '@appwrite.io'],
            'senderName' => 'Audit Sender',
            'senderEmail' => 'audit-sender@appwrite.io',
            'host' => 'maildev',
            'port' => 1025,
            'username' => 'user',
            'password' => 'password',
        ]);

        $this->assertSame(204, $response['headers']['status-code']);

        // The audit is written asynchronously by the audits worker, which can
        // trail the suite's traffic by well over 15 seconds under CI load.
        $this->assertEventually(function () use ($headers) {
            $events = $this->client->call(Client::METHOD_GET, '/activities/events', $headers, [
                'queries' => [
                    AuditQuery::equal('event', 'project.smtp.test')->toString(),
                ],
            ]);

            $this->assertSame(200, $events['headers']['status-code']);
            $this->assertNotEmpty($events['body']['events']);

            foreach ($events['body']['events'] as $event) {
                $this->assertSame('project.smtp.test', $event['event']);
                $this->assertSame('project/' . $this->getProject()['$id'], $event['resource']);
            }
        }, timeoutMs: 60000, waitMs: 500);
    }

    public function testListProjectStages(): void
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->listStages($projectId);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['stages']);
        $this->assertCount(\count(Config::getParam('onboarding', [])), $response['body']['stages']);

        $ids = array_column($response['body']['stages'], 'id');
        $this->assertContains('tablesDB.create', $ids);
        $this->assertContains('vectorsDB.create', $ids);
        $this->assertContains('storage.createBucket', $ids);
        $this->assertContains('functions.create', $ids);
        $this->assertContains('cli.install', $ids);
        $this->assertContains('mcp.install', $ids);
        $this->assertContains('app.request', $ids);

        foreach ($response['body']['stages'] as $stage) {
            $this->assertSame($stage['id'], $stage['sdk']);
            $this->assertArrayHasKey('status', $stage);
            $this->assertArrayHasKey('at', $stage);
            $this->assertArrayHasKey('actorType', $stage);
        }
    }

    public function testListProjectStagesWithoutAuthentication(): void
    {
        $response = $this->listStages($this->getProject()['$id'], false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateProjectStageSkip(): void
    {
        $projectId = $this->getProject()['$id'];
        $method = 'tablesDB.create';

        $response = $this->updateStage($projectId, $method, true);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($method, $response['body']['id']);
        $this->assertSame($method, $response['body']['sdk']);
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $response['body']['status']);
        $this->assertNotEmpty($response['body']['at']);
        $this->assertSame(ACTOR_TYPE_USER, $response['body']['actorType']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($response['body']['at']));

        $list = $this->listStages($projectId);
        $this->assertSame(200, $list['headers']['status-code']);
        $databaseStage = null;
        foreach ($list['body']['stages'] as $stage) {
            if ($stage['id'] === $method) {
                $databaseStage = $stage;
                break;
            }
        }
        $this->assertNotNull($databaseStage);
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $databaseStage['status']);
        $this->assertSame(ACTOR_TYPE_USER, $databaseStage['actorType']);

        $response = $this->updateStage($projectId, 'unknown.method', true);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);
    }

    public function testUpdateProjectStageSkipFalseLeavesPending(): void
    {
        $projectId = $this->getProject()['$id'];
        $method = 'storage.createBucket';

        $response = $this->updateStage($projectId, $method, false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($method, $response['body']['id']);
        $this->assertSame('pending', $response['body']['status']);
    }

    public function testUpdateProjectStageWithoutAuthentication(): void
    {
        $response = $this->updateStage($this->getProject()['$id'], 'tablesDB.create', true, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testPingWithMcpSdkCompletesInstallStage(): void
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/ping', [
            'x-appwrite-project' => $projectId,
            'x-sdk-name' => 'mcp',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $stage = $this->awaitStage($projectId, 'mcp.install', ONBOARDING_STATUS_COMPLETED);
        $this->assertNotEmpty($stage['at']);
        $this->assertSame(ACTOR_TYPE_GUEST, $stage['actorType']);
    }

    public function testPingWithCliSdkCompletesInstallStage(): void
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/ping', [
            'x-appwrite-project' => $projectId,
            'x-sdk-name' => 'cli',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $stage = $this->awaitStage($projectId, 'cli.install', ONBOARDING_STATUS_COMPLETED);
        $this->assertNotEmpty($stage['at']);
        $this->assertSame(ACTOR_TYPE_GUEST, $stage['actorType']);
    }

    public function testPingWithCliLanguageCompletesInstallStage(): void
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/ping', [
            'x-appwrite-project' => $projectId,
            'x-sdk-language' => 'cli',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $this->awaitStage($projectId, 'cli.install', ONBOARDING_STATUS_COMPLETED);
    }

    public function testMcpInstallStageIsNotRewritten(): void
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];

        $first = $this->client->call(Client::METHOD_GET, '/ping', [
            'x-appwrite-project' => $projectId,
            'x-sdk-name' => 'mcp',
        ]);
        $this->assertSame(200, $first['headers']['status-code']);

        $stage = $this->awaitStage($projectId, 'mcp.install', ONBOARDING_STATUS_COMPLETED);
        $this->assertSame(ACTOR_TYPE_GUEST, $stage['actorType']);
        $at = $stage['at'];
        $this->assertNotEmpty($at);

        $this->assertSame('pending', $this->getStage($projectId, 'teams.create')['status']);

        // The second MCP request also completes teams.create, so its stage write is observable.
        $second = $this->client->call(Client::METHOD_POST, '/teams', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
            'x-sdk-name' => 'mcp',
        ], [
            'teamId' => Id::unique(),
            'name' => 'Onboarding',
        ]);
        $this->assertSame(201, $second['headers']['status-code']);
        $this->awaitStage($projectId, 'teams.create', ONBOARDING_STATUS_COMPLETED);

        $again = $this->getStage($projectId, 'mcp.install');
        $this->assertNotNull($again);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $again['status']);
        $this->assertSame($at, $again['at']);
        $this->assertSame(ACTOR_TYPE_GUEST, $again['actorType']);
    }

    public function testSkippedStageUpgradesToCompleted(): void
    {
        $projectId = $this->getProject()['$id'];

        $skip = $this->updateStage($projectId, 'teams.create', true);
        $this->assertSame(200, $skip['headers']['status-code']);
        $this->assertSame(ONBOARDING_STATUS_SKIPPED, $skip['body']['status']);

        $response = $this->client->call(Client::METHOD_POST, '/teams', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'teamId' => Id::unique(),
            'name' => 'Onboarding',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $this->awaitStage($projectId, 'teams.create', ONBOARDING_STATUS_COMPLETED);
    }

    public function testCreateVideoProfileCompletesStage(): void
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];

        $this->assertSame('pending', $this->getStage($projectId, 'project.createVideoProfile')['status']);

        $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ], [
            'profileId' => ID::unique(),
            'name' => 'onboarding-' . ID::unique(),
            'videoBitRate' => 1000000,
            'audioBitRate' => 64000,
            'width' => 640,
            'height' => 360,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $stage = $this->awaitStage($projectId, 'project.createVideoProfile', ONBOARDING_STATUS_COMPLETED);
        $this->assertSame(ACTOR_TYPE_KEY_PROJECT, $stage['actorType']);
        $this->assertSame('pending', $this->getStage($projectId, 'videos.create')['status']);
    }

    public function testCreateVectorsDBDatabaseCompletesStage(): void
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/vectorsdb', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'databaseId' => Id::unique(),
            'name' => 'Onboarding',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $this->awaitStage($projectId, 'vectorsDB.create', ONBOARDING_STATUS_COMPLETED);
    }

    public function testCreateUsageMonitorCompletesStage(): void
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];

        $this->assertSame('pending', $this->getStage($projectId, 'monitors.createUsageMonitor')['status']);

        $response = $this->client->call(Client::METHOD_POST, '/monitors/usage', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ], [
            'monitorId' => ID::unique(),
            'name' => 'onboarding-' . ID::unique(),
            'rules' => [Query::greaterThan('network.outbound', 1000000)->toString()],
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $stage = $this->awaitStage($projectId, 'monitors.createUsageMonitor', ONBOARDING_STATUS_COMPLETED);
        $this->assertSame(ACTOR_TYPE_KEY_PROJECT, $stage['actorType']);
        $this->assertSame('pending', $this->getStage($projectId, 'monitors.createHttpMonitor')['status']);
    }

    public function testAppRequestIgnoresConsoleAndCompletesOnKeyRequest(): void
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];

        $this->assertSame('pending', $this->getStage($projectId, 'app.request')['status']);

        // The Console team browsing the project is not the project's app talking to Appwrite.
        $console = $this->client->call(Client::METHOD_GET, '/users', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ]);
        $this->assertSame(200, $console['headers']['status-code']);

        $server = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ]);
        $this->assertSame(200, $server['headers']['status-code']);

        // A completed stage is never rewritten, so a key actor proves the Console call didn't count.
        $stage = $this->awaitStage($projectId, 'app.request', ONBOARDING_STATUS_COMPLETED);
        $this->assertNotEmpty($stage['at']);
        $this->assertSame(ACTOR_TYPE_KEY_PROJECT, $stage['actorType']);
    }

    public function testAppRequestSkipsFailedRequestsAndCompletesOnClientRequest(): void
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];

        // A failed request doesn't count.
        $failed = $this->client->call(Client::METHOD_GET, '/users/' . ID::unique(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ]);
        $this->assertSame(404, $failed['headers']['status-code']);

        $ping = $this->client->call(Client::METHOD_GET, '/ping', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertSame(200, $ping['headers']['status-code']);

        // A guest actor, not the key: the failed key request left the stage pending.
        $stage = $this->awaitStage($projectId, 'app.request', ONBOARDING_STATUS_COMPLETED);
        $this->assertSame(ACTOR_TYPE_GUEST, $stage['actorType']);
    }

    public function testSkippingACompletedStageKeepsItCompleted(): void
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];

        $ping = $this->client->call(Client::METHOD_GET, '/ping', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertSame(200, $ping['headers']['status-code']);
        $completed = $this->awaitStage($projectId, 'app.request', ONBOARDING_STATUS_COMPLETED);

        $response = $this->updateStage($projectId, 'app.request', true);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $response['body']['status']);
        $this->assertSame(ACTOR_TYPE_GUEST, $response['body']['actorType']);

        $stage = $this->getStage($projectId, 'app.request');
        $this->assertSame(ONBOARDING_STATUS_COMPLETED, $stage['status']);
        $this->assertSame($completed['at'], $stage['at']);
    }

    public function testCreateProjectKeyFromConsoleCompletesStageOnPathProject(): void
    {
        $projectId = $this->getProject(fresh: true)['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];

        $project = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, $headers);
        $this->assertSame(200, $project['headers']['status-code']);
        $headers['x-appwrite-organization'] = $project['body']['teamId'];

        $this->assertSame('pending', $this->getStage($projectId, 'organization.createProjectKey')['status']);

        // The request runs on the console project; the stage belongs to the project in the path.
        $key = $this->client->call(Client::METHOD_POST, '/organization/projects/' . $projectId . '/keys', $headers, [
            'keyId' => Id::unique(),
            'name' => 'Onboarding',
            'scopes' => ['users.read'],
        ]);
        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertSame('Onboarding', $key['body']['name']);
        $this->assertSame(['users.read'], $key['body']['scopes']);

        $this->awaitStage($projectId, 'organization.createProjectKey', ONBOARDING_STATUS_COMPLETED);
    }

    protected function listStages(string $projectId, bool $authenticated = true): mixed
    {
        // Stages live under /projects (console scope); use the root console session.
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ];

        if ($authenticated) {
            $headers['origin'] = 'http://localhost';
            $headers['cookie'] = 'a_session_console=' . $this->getRoot()['session'];
        }

        return $this->client->call(Client::METHOD_GET, '/projects/' . $projectId . '/stages', $headers, []);
    }

    protected function updateStage(string $projectId, string $stageId, bool $skip, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ];

        if ($authenticated) {
            $headers['origin'] = 'http://localhost';
            $headers['cookie'] = 'a_session_console=' . $this->getRoot()['session'];
        }

        return $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/stages/' . rawurlencode($stageId), $headers, [
            'skip' => $skip,
        ]);
    }

    /**
     * @return array<string, mixed>|null
     */
    protected function getStage(string $projectId, string $stageId): ?array
    {
        $list = $this->listStages($projectId);
        $this->assertSame(200, $list['headers']['status-code']);

        foreach ($list['body']['stages'] as $stage) {
            if ($stage['id'] === $stageId) {
                return $stage;
            }
        }

        return null;
    }

    /**
     * @return array<string, mixed>
     */
    protected function awaitStage(string $projectId, string $stageId, string $status): array
    {
        $stage = null;
        $this->assertEventually(function () use ($projectId, $stageId, $status, &$stage) {
            $stage = $this->getStage($projectId, $stageId);
            $this->assertNotNull($stage);
            $this->assertSame($status, $stage['status']);
        });

        return $stage;
    }
}

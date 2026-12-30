<?php

declare(strict_types=1);

namespace Tests\E2E\General;

use CURLFile;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideNone;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;
use WebSocket\Client as WebSocketClient;
use WebSocket\ConnectionException;

final class AbuseTest extends Scope
{
    use ProjectCustom;
    use SideNone;

    private const int MEMBERSHIP_STATUS_PERIOD = 3600;

    private const int ACCOUNT_CREATE_PERIOD = 3600;

    private const int COUNTING_SECONDS = 20;

    protected function setUp(): void
    {
        parent::setUp();

        if (System::getEnv('_APP_OPTIONS_ABUSE') === 'disabled') {
            $this->markTestSkipped('Abuse is not enabled.');
        }
    }

    #[Group('abuseEnabled')]
    public function testAccountJwtLimitAcrossPhpAndRust(): void
    {
        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '') {
            $this->markTestSkipped('Requires the Rust API alongside PHP.');
        }
        $this->assertNotSame($this->client->getEndpoint(), $endpoint);
        $rust = (new Client())->setEndpoint($endpoint);
        $project = $this->getProject()['$id'];
        $headers = [];
        foreach (['php', 'rust'] as $first) {
            $user = $this->getUser(true);
            $headers[$first] = [
                'host' => 'appwrite.test',
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $project,
                'cookie' => 'a_session_' . $project . '=' . $user['session'],
            ];
        }

        // Two users start at opposite servers so each server receives request 121.
        $this->startCountingInOneWindow(60);
        $reset = (\intdiv(\time(), 60) + 1) * 60;
        // Test for SUCCESS
        $batchSize = 10;
        $servers = ['php' => $this->client, 'rust' => $rust];
        for ($sent = 0; $sent < 120; $sent += $batchSize) {
            foreach ($servers as $first => $server) {
                $context = "Starting on $first, after $sent requests";
                $requests = \array_fill(0, $batchSize, [Client::METHOD_POST, '/account/jwts', $headers[$first], []]);
                $remaining = [];
                foreach ($server->callConcurrently($requests) as $response) {
                    $this->assertSame(201, $response['headers']['status-code'], $context);
                    $this->assertNotEmpty($response['body']['jwt'], $context);
                    $this->assertSame('120', $response['headers']['x-ratelimit-limit'], $context);
                    $this->assertSame((string) $reset, $response['headers']['x-ratelimit-reset'], $context);
                    $remaining[] = $response['headers']['x-ratelimit-remaining'];
                }

                // Requests can reach the counter in any order within a batch.
                \rsort($remaining, SORT_NUMERIC);
                $expected = \range(119 - $sent, 120 - $sent - $batchSize);
                $this->assertSame(\array_map('strval', $expected), $remaining, $context);
            }
            $servers = ['php' => $servers['rust'], 'rust' => $servers['php']];
        }

        // Test for FAILURE
        foreach ($servers as $first => $server) {
            $response = $server->call(Client::METHOD_POST, '/account/jwts', $headers[$first]);
            $context = "Starting on $first, request 121";
            $this->assertSame(429, $response['headers']['status-code'], $context);
            $this->assertSame('general_rate_limit_exceeded', $response['body']['type'], $context);
            $this->assertNotContains('jwt', \array_keys($response['body']), $context);
        }

        \time_sleep_until($reset + 0.5);
        foreach ($headers as $session) {
            foreach ([$this->client, $rust] as $index => $server) {
                $response = $server->call(Client::METHOD_POST, '/account/jwts', $session);
                $this->assertSame(201, $response['headers']['status-code']);
                $this->assertNotEmpty($response['body']['jwt']);
                $this->assertSame((string) (119 - $index), $response['headers']['x-ratelimit-remaining']);
                $this->assertSame((string) ($reset + 60), $response['headers']['x-ratelimit-reset']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseIncreasedLimitProject(): void
    {
        $increasedLimitProjects = \array_values(\array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_OPTIONS_ABUSE_INCREASED_LIMIT_PROJECTS', '')))));
        if (empty($increasedLimitProjects)) {
            $this->markTestSkipped('No projects with increased rate limits configured.');
        }

        $projectId = $increasedLimitProjects[0];

        $team = $this->createTeamFixture([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'teamId' => Id::unique(),
            'name' => 'Increased Limit Team',
        ]);

        $this->assertSame(200, $team['headers']['status-code']);

        $project = $this->client->call(Client::METHOD_POST, '/projects', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'projectId' => $projectId,
            'region' => System::getEnv('_APP_REGION', 'default'),
            'name' => 'Increased Limit Project',
            'teamId' => $team['body']['$id'],
        ]);

        // 409 means the project is left over from a previous run against the same stack
        $this->assertContains($project['headers']['status-code'], [201, 409]);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-forwarded-for' => '198.51.100.' . random_int(1, 254),
        ], [
            'userId' => Id::unique(),
            'email' => 'increased.limit.' . bin2hex(random_bytes(8)) . '@example.com',
            'password' => 'password',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        // The headers report the limit closest to its cap: the per-email one, 1 a week, raised a hundredfold
        $this->assertEquals(100, $response['headers']['x-ratelimit-limit']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '198.51.100.' . random_int(1, 254),
        ], [
            'userId' => Id::unique(),
            'email' => 'default.limit.' . bin2hex(random_bytes(8)) . '@example.com',
            'password' => 'password',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertEquals(1, $response['headers']['x-ratelimit-limit']);
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateDocumentCollectionsAPI(): void
    {
        $data = $this->createCollectionOrTable();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];
        $max = 120;

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'documentId' => Id::unique(),
                'data' => [
                    'title' => 'The Hulk ' . $i,
                ],
            ]);

            if ($i < $max) {
                $this->assertSame(201, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateDocumentCollectionsAPI(): void
    {
        $data = $this->createCollectionOrTable();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];
        $max = 120;

        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'documentId' => Id::unique(),
            'data' => [
                'title' => 'The Hulk',
            ],
        ]);

        $documentId = $document['body']['$id'];

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $response = $this->client->call(Client::METHOD_PATCH, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $documentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'data' => [
                    'title' => 'The Hulk ' . $i,
                ],
            ]);

            if ($i < $max) {
                $this->assertSame(200, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseDeleteDocumentCollectionsAPI(): void
    {
        $data = $this->createCollectionOrTable();
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];
        $max = 60;

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'documentId' => Id::unique(),
                'data' => [
                    'title' => 'The Hulk',
                ],
            ]);

            $documentId = $document['body']['$id'];

            $response = $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $documentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]);

            if ($i < $max) {
                $this->assertSame(204, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateDocumentTablesAPI(): void
    {
        $data = $this->createCollectionOrTable(false);
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];
        $max = 120;

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $collectionId . '/rows', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'rowId' => Id::unique(),
                'data' => [
                    'title' => 'The Hulk ' . $i,
                ],
            ]);

            if ($i < $max) {
                $this->assertSame(201, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateDocumentTablesAPI(): void
    {
        $data = $this->createCollectionOrTable(false);
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];
        $max = 120;

        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $collectionId . '/rows', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'rowId' => Id::unique(),
            'data' => [
                'title' => 'The Hulk',
            ],
        ]);

        $rowId = $row['body']['$id'];

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $response = $this->client->call(Client::METHOD_PATCH, '/tablesdb/' . $databaseId . '/tables/' . $collectionId . '/rows/' . $rowId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'data' => [
                    'title' => 'The Hulk ' . $i,
                ],
            ]);

            if ($i < $max) {
                $this->assertSame(200, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseDeleteDocumentTablesAPI(): void
    {
        $data = $this->createCollectionOrTable(false);
        $databaseId = $data['databaseId'];
        $collectionId = $data['collectionId'];
        $max = 60;

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $document = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $collectionId . '/rows', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'rowId' => Id::unique(),
                'data' => [
                    'title' => 'The Hulk',
                ],
            ]);

            $documentId = $document['body']['$id'];

            $response = $this->client->call(Client::METHOD_DELETE, '/tablesdb/' . $databaseId . '/tables/' . $collectionId . '/rows/' . $documentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]);

            if ($i < $max) {
                $this->assertSame(204, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseQueryDocumentsCollectionsAPI(): void
    {
        $data = $this->createCollectionOrTable();

        $this->assertQueryLimited('/databases/' . $data['databaseId'] . '/collections/' . $data['collectionId'] . '/documents/query');
    }

    #[Group('abuseEnabled')]
    public function testAbuseQueryRowsTablesAPI(): void
    {
        $data = $this->createCollectionOrTable(false);

        $this->assertQueryLimited('/tablesdb/' . $data['databaseId'] . '/tables/' . $data['collectionId'] . '/rows/query');
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateFile(): void
    {
        $data = $this->createBucket();
        $bucketId = $data['bucketId'];
        $max = 60;

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'fileId' => Id::unique(),
                'file' => new CURLFile(realpath(__DIR__ . '/../../resources/logo.png'), 'image/png', 'permissions.png'),
            ]);

            if ($i < $max) {
                $this->assertSame(201, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateFile(): void
    {
        $data = $this->createBucket();
        $bucketId = $data['bucketId'];
        $max = 60;

        $response = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../resources/logo.png'), 'image/png', 'permissions.png'),
        ]);

        $fileId = $response['body']['$id'];

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $response = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $fileId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'name' => 'permissions' . $i . '.png',
            ]);

            if ($i < $max) {
                $this->assertSame(200, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseDeleteFile(): void
    {
        $data = $this->createBucket();
        $bucketId = $data['bucketId'];
        $max = 60;

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i <= $max + 1; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'fileId' => Id::unique(),
                'file' => new CURLFile(realpath(__DIR__ . '/../../resources/logo.png'), 'image/png', 'permissions.png'),
            ]);

            $fileId = $response['body']['$id'];

            $response = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId . '/files/' . $fileId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]);

            if ($i < $max) {
                $this->assertSame(204, $response['headers']['status-code']);
            } else {
                $this->assertSame(429, $response['headers']['status-code']);
            }
        }
    }

    #[Group('abuseEnabled')]
    public function testAbuseGetFilePreview(): void
    {
        $bucketId = $this->createBucket()['bucketId'];
        $max = 60;

        $fileIds = [];
        for ($i = 0; $i < 2; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'fileId' => Id::unique(),
                'file' => new CURLFile(realpath(__DIR__ . '/../../resources/logo.png'), 'image/png', 'preview.png'),
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $fileIds[] = $response['body']['$id'];
        }

        $headers = [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '198.51.100.' . \random_int(1, 254),
        ];

        // Each width is a distinct transform, so none of these are answered from the preview cache.
        $this->startCountingInOneWindow(60);
        for ($i = 0; $i < $max; $i++) {
            $response = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileIds[0] . '/preview', $headers, ['width' => $i + 1]);
            $this->assertSame(200, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileIds[0] . '/preview', $headers, ['width' => $max + 1]);
        $this->assertSame(429, $response['headers']['status-code'], 'A guest previewing past the limit is throttled');

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileIds[0] . '/preview', $headers, ['width' => $max + 2, 'fileId' => $fileIds[1]]);
        $this->assertSame(429, $response['headers']['status-code'], 'A query param cannot replace the file ID in the limit key');

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileIds[1] . '/preview', $headers, ['width' => 1]);
        $this->assertSame(200, $response['headers']['status-code'], 'Another file has its own limit');
    }

    private function assertQueryLimited(string $path): void
    {
        $max = 120;
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '198.51.100.' . random_int(1, 254),
        ];

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i < $max; $i++) {
            $response = $this->client->call(Client::METHOD_POST, $path, $headers, ['queries' => []]);
            $this->assertSame(200, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_POST, $path, $headers, ['queries' => []]);
        $this->assertSame(429, $response['headers']['status-code'], 'A guest querying past the limit is throttled');
    }

    private function assertAvatarFetchLimited(string $path): void
    {
        $max = 60;
        $headers = [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '198.51.100.' . \random_int(1, 254),
        ];

        $this->startCountingInOneWindow(60);
        for ($i = 0; $i < $max; $i++) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, ['url' => 'http://127.0.0.1/?request=' . $i]);
            $this->assertNotSame(429, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_GET, $path, $headers, ['url' => 'http://127.0.0.1/?request=' . $max]);
        $this->assertSame(429, $response['headers']['status-code'], 'A guest fetching past the limit is throttled');
    }

    private function createCollectionOrTable(bool $isCollection = true): array
    {
        $api = $isCollection ? '/databases' : '/tablesdb';

        $database = $this->client->call(Client::METHOD_POST, $api, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'AbuseDatabase',
        ]);

        $this->assertSame(201, $database['headers']['status-code']);
        $this->assertSame('AbuseDatabase', $database['body']['name']);

        $databaseId = $database['body']['$id'];

        $endpoint = $isCollection ? 'collections' : 'tables';
        $idParam = $isCollection ? 'collectionId' : 'tableId';
        $attributePath = $isCollection ? 'attributes' : 'columns';

        $movies = $this->client->call(Client::METHOD_POST, $api . '/' . $databaseId . "/$endpoint", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            $idParam => Id::unique(),
            'name' => 'Movies',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $collectionId = $movies['body']['$id'];

        $this->client->call(Client::METHOD_POST, $api . '/' . $databaseId . "/$endpoint/" . $collectionId . "/$attributePath/string", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'key' => 'title',
            'size' => 256,
            'required' => true,
        ]);

        $attrEndpoint = $isCollection
            ? '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/title'
            : '/tablesdb/' . $databaseId . '/tables/' . $collectionId . '/columns/title';

        $this->assertEventually(function () use ($attrEndpoint) {
            $attr = $this->client->call(Client::METHOD_GET, $attrEndpoint, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertSame(200, $attr['headers']['status-code']);
            $this->assertSame('available', $attr['body']['status']);
        }, 30_000, 500);

        return [
            'databaseId' => $databaseId,
            'collectionId' => $collectionId,
        ];
    }

    private function createBucket(): array
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        return [
            'bucketId' => $bucket['body']['$id'],
        ];
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateMembershipStatus(): void
    {
        $team = $this->client->call(Client::METHOD_POST, '/teams', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'teamId' => Id::unique(),
            'name' => 'Abuse Team',
        ]);
        $this->assertSame(201, $team['headers']['status-code']);

        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $team['body']['$id'] . '/memberships', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'email' => 'abuse.' . \bin2hex(\random_bytes(8)) . '@example.com',
            'roles' => ['developer'],
            'url' => 'http://localhost/join',
        ]);
        $this->assertSame(201, $membership['headers']['status-code']);

        $path = '/teams/' . $team['body']['$id'] . '/memberships/' . $membership['body']['$id'] . '/status';
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '198.51.100.' . \random_int(1, 254),
        ];

        $this->startCountingInOneWindow(self::MEMBERSHIP_STATUS_PERIOD);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
                'userId' => Id::unique(),
                'secret' => 'wrong-secret',
            ]);
            $this->assertNotSame(429, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
            'userId' => $membership['body']['userId'],
            'secret' => 'wrong-secret',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'Changing the user ID must not reset the limit on secret guesses');
    }

    #[Group('abuseEnabled')]
    public function testAbuseRecoveryOtpGuesses(): void
    {
        // A recovery OTP is six digits and nothing records a failed attempt on the token, so this limit is the
        // only cap on guessing it. A key is trusted with throughput, not with the inbox the code was sent to.
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => Id::unique(),
            'email' => 'recovery.' . \bin2hex(\random_bytes(8)) . '@example.com',
            'password' => 'password-' . \bin2hex(\random_bytes(4)),
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $guess = [
            'tokenId' => $user['body']['$id'],
            'secret' => '000000',
            'password' => 'password-' . \bin2hex(\random_bytes(4)),
        ];

        $this->startCountingInOneWindow(3600);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', $server, $guess);
            $this->assertSame(401, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', $server, $guess);
        $this->assertSame(429, $response['headers']['status-code'], 'A key past the limit is throttled');
    }

    #[Group('abuseEnabled')]
    public function testAbuseTokenSessionGuesses(): void
    {
        // The same six digit code logs the account in through this route, and a wrong guess costs the caller
        // nothing, so its per account failure limits must count the key too.
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => Id::unique(),
            'email' => 'token.' . \bin2hex(\random_bytes(8)) . '@example.com',
            'password' => 'password-' . \bin2hex(\random_bytes(4)),
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $guess = [
            'tokenId' => $user['body']['$id'],
            'secret' => '000000',
        ];

        $this->startCountingInOneWindow(3600);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $server, $guess);
            $this->assertSame(401, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $server, $guess);
        $this->assertSame(429, $response['headers']['status-code'], 'A key past the limit is throttled');
    }

    #[Group('abuseEnabled')]
    public function testAbuseEmailSessionLimitPerProjectAccount(): void
    {
        $email = 'login.' . \bin2hex(\random_bytes(8)) . '@example.com';
        $password = 'password-' . \bin2hex(\random_bytes(4));
        $projects = [$this->getProject(), $this->getProject(true)];

        foreach ($projects as $project) {
            $user = $this->client->call(Client::METHOD_POST, '/users', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $project['apiKey'],
            ], [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $user['headers']['status-code']);
        }

        $headers = fn (array $project): array => [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-forwarded-for' => '2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':' . \dechex(\random_int(1, 0xffff)) . '::1',
        ];

        $this->startCountingInOneWindow(3600);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($projects[0]), [
                'email' => $email,
                'password' => 'wrong-password',
            ]);
            $this->assertSame(401, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($projects[0]), [
            'email' => \strtoupper($email),
            'password' => 'wrong-password',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'Changing the email case must not reset the limit');

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($projects[1]), [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $response['headers']['status-code'], 'Another project keeps its own limit');

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($projects[0]), [
            'email' => $email,
            'password' => 'wrong-password',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'A sign in on another project must not reset the limit');
    }

    #[Group('abuseEnabled')]
    public function testAbuseRecoveryLimitPerProjectAddress(): void
    {
        // An address repeats across projects, so a guest on one project must not spend another project's quota.
        $email = 'recovery.' . \bin2hex(\random_bytes(8)) . '@example.com';
        $projects = [$this->getProject(), $this->getProject(true)];

        // Only the first project holds the account; recovery answers 201 either way, so no account is needed
        // to spend a count.
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projects[0]['$id'],
            'x-appwrite-key' => $projects[0]['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password-' . \bin2hex(\random_bytes(4)),
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        // A new IP every request, so the per-IP limit of the route never applies.
        $headers = fn (array $project): array => [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-forwarded-for' => '2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':' . \dechex(\random_int(1, 0xffff)) . '::1',
        ];

        $this->startCountingInOneWindow(3600);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers($projects[1]), [
                'email' => $email,
                'url' => 'http://localhost/recovery',
            ]);
            $this->assertSame(201, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers($projects[1]), [
            'email' => \strtoupper($email),
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'Changing the email case must not reset the limit');

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers($projects[0]), [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertSame(201, $response['headers']['status-code'], 'Another project keeps its own limit');
    }

    #[Group('abuseEnabled')]
    public function testAbuseMfaChallengeLimitPerProjectAccount(): void
    {
        // A user ID is project local and chosen by the caller, so the same one can exist in two projects.
        $userId = 'abuse' . \bin2hex(\random_bytes(8));
        $projects = [$this->getProject(), $this->getProject(true)];
        $sessions = [];

        foreach ($projects as $project) {
            $server = [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $project['apiKey'],
            ];

            $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
                'userId' => $userId,
                'email' => 'mfa.' . \bin2hex(\random_bytes(8)) . '@example.com',
                'password' => 'password-' . \bin2hex(\random_bytes(4)),
            ]);
            $this->assertSame(201, $user['headers']['status-code']);

            $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $server);
            $this->assertSame(201, $session['headers']['status-code']);
            $sessions[$project['$id']] = $session['body']['secret'];
        }

        $headers = fn (array $project): array => [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-session' => $sessions[$project['$id']],
            'x-forwarded-for' => '2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':' . \dechex(\random_int(1, 0xffff)) . '::1',
        ];

        $this->startCountingInOneWindow(3600);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers($projects[1]), [
                'factor' => 'totp',
            ]);
            $this->assertSame(201, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers($projects[1]), [
            'factor' => 'totp',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'An account past the limit is throttled');

        $response = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers($projects[0]), [
            'factor' => 'totp',
        ]);
        $this->assertSame(201, $response['headers']['status-code'], 'The same user ID in another project keeps its own limit');
    }

    #[Group('abuseEnabled')]
    public function testAbuseEmailSessionFailuresPerIp(): void
    {
        $email = 'login.' . \bin2hex(\random_bytes(8)) . '@example.com';
        $password = 'password-' . \bin2hex(\random_bytes(4));
        $project = $this->getProject();

        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $headers = fn (string $ip): array => [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-forwarded-for' => $ip,
        ];
        $ip = '2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':' . \dechex(\random_int(1, 0xffff)) . '::1';

        $spray = function (int $from, int $to) use ($headers, $ip): void {
            // A new email every attempt, so the per-email limit never applies.
            for ($i = $from; $i < $to; $i++) {
                $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($ip), [
                    'email' => 'spray.' . \bin2hex(\random_bytes(8)) . '@example.com',
                    'password' => 'wrong-password',
                ]);
                $this->assertSame(401, $response['headers']['status-code'], 'Failure ' . ($i + 1) . ' is within the limit');
            }
        };

        $this->startCountingInOneWindow(3600);
        $spray(0, 50);

        // Logging in to an account of one's own between guesses must not buy more guesses.
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($ip), [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $spray(50, 100);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($ip), [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'An IP over its failures is refused, even with the right password');

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($ip . '2'), [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'Another address in the same /64 shares its count');

        // Refused requests are not failed attempts: an IP over its cap must not spend another account's quota.
        $victim = 'victim.' . \bin2hex(\random_bytes(8)) . '@example.com';
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers($ip), [
                'email' => $victim,
                'password' => 'wrong-password',
            ]);
            $this->assertSame(429, $response['headers']['status-code']);
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers('2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':2::1'), [
            'email' => $victim,
            'password' => 'wrong-password',
        ]);
        $this->assertSame(401, $response['headers']['status-code'], 'The refused attempts left the account its own quota');

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers('2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':1::1'), [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $response['headers']['status-code'], 'Another IP keeps its own count');
    }

    #[Group('abuseEnabled')]
    public function testAbuseLimitIgnoresHost(): void
    {
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':' . \dechex(\random_int(1, 0xffff)) . '::1',
        ];

        $this->startCountingInOneWindow(self::ACCOUNT_CREATE_PERIOD);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
                'userId' => Id::unique(),
                'email' => 'host.' . \bin2hex(\random_bytes(8)) . '@example.com',
                'password' => 'password',
            ]);
            $this->assertSame(201, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            ...$headers,
            'host' => 'abuse-' . \bin2hex(\random_bytes(4)) . '.example.com',
        ], [
            'userId' => Id::unique(),
            'email' => 'host.' . \bin2hex(\random_bytes(8)) . '@example.com',
            'password' => 'password',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'Changing the Host header must not reset the limit');

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            ...$headers,
            'x-forwarded-host' => 'abuse-' . \bin2hex(\random_bytes(4)) . '.example.com',
        ], [
            'userId' => Id::unique(),
            'email' => 'host.' . \bin2hex(\random_bytes(8)) . '@example.com',
            'password' => 'password',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'Changing the forwarded host must not reset the limit');
    }

    #[Group('abuseEnabled')]
    public function testAbuseGetAvatarImage(): void
    {
        $this->assertAvatarFetchLimited('/avatars/image');
    }

    #[Group('abuseEnabled')]
    public function testAbuseGetAvatarFavicon(): void
    {
        $this->assertAvatarFetchLimited('/avatars/favicon');
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateTransactionOperationsCollectionsAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_POST, '/databases/transactions/' . Id::unique() . '/operations', ['operations' => []], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateTransactionOperationsTablesAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_POST, '/tablesdb/transactions/' . Id::unique() . '/operations', ['operations' => []], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateTransactionCollectionsAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_POST, '/databases/transactions', [], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateTransactionCollectionsAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_PATCH, '/databases/transactions/' . Id::unique(), ['rollback' => true], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseDeleteTransactionCollectionsAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_DELETE, '/databases/transactions/' . Id::unique(), [], 60);
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateTransactionTablesAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_POST, '/tablesdb/transactions', [], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateTransactionTablesAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_PATCH, '/tablesdb/transactions/' . Id::unique(), ['rollback' => true], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseDeleteTransactionTablesAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_DELETE, '/tablesdb/transactions/' . Id::unique(), [], 60);
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateTransactionDocumentsDBAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_POST, '/documentsdb/transactions', [], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateTransactionDocumentsDBAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_PATCH, '/documentsdb/transactions/' . Id::unique(), ['rollback' => true], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseDeleteTransactionDocumentsDBAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_DELETE, '/documentsdb/transactions/' . Id::unique(), [], 60);
    }

    #[Group('abuseEnabled')]
    public function testAbuseCreateTransactionVectorsDBAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_POST, '/vectorsdb/transactions', [], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseUpdateTransactionVectorsDBAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_PATCH, '/vectorsdb/transactions/' . Id::unique(), ['rollback' => true], 120);
    }

    #[Group('abuseEnabled')]
    public function testAbuseDeleteTransactionVectorsDBAPI(): void
    {
        $this->assertGuestLimited(Client::METHOD_DELETE, '/vectorsdb/transactions/' . Id::unique(), [], 60);
    }

    #[Group('abuseEnabled')]
    public function testAbuseLimitWithOutOfRangeContentRange(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '2001:db8:' . \dechex(\random_int(1, 0xffff)) . ':' . \dechex(\random_int(1, 0xffff)) . '::1',
            'content-range' => 'bytes 9223372036854775807-9223372036854775807/9223372036854775807',
        ];

        $this->startCountingInOneWindow(3600);
        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
                'userId' => Id::unique(),
                'email' => 'range.' . \bin2hex(\random_bytes(8)) . '@example.com',
                'password' => 'password',
            ]);
            $this->assertNotSame(429, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => 'range.' . \bin2hex(\random_bytes(8)) . '@example.com',
            'password' => 'password',
        ]);
        $this->assertSame(429, $response['headers']['status-code'], 'A Content-Range header must not bypass the limit');
    }

    #[Group('abuseEnabled')]
    public function testCreateFileWithOutOfRangeContentRange(): void
    {
        $bucketId = $this->createBucket()['bucketId'];

        foreach ([
            'bytes 9223372036854775807-9223372036854775807/9223372036854775807',
            'bytes 0-99999999999999999999/99999999999999999999',
        ] as $contentRange) {
            $fileId = Id::unique();
            $response = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-id' => $fileId,
                'content-range' => $contentRange,
                'x-forwarded-for' => '203.0.113.' . \random_int(1, 254),
            ], [
                'fileId' => $fileId,
                'file' => new CURLFile(realpath(__DIR__ . '/../../resources/logo.png'), 'image/png', 'range.png'),
            ]);

            $this->assertSame(400, $response['headers']['status-code'], $contentRange);
            $this->assertSame('storage_invalid_content_range', $response['body']['type'], $contentRange);
        }
    }

    #[Group('abuseEnabled')]
    public function testGraphQLComplexityIgnoresInvalidLimits(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $query = 'query listUsers($first: [String!], $second: [String!]) {
            first: usersList(queries: $first) { total users { _id } }
            second: usersList(queries: $second) { total }
        }';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/graphql', $headers, [
            'query' => $query,
            'variables' => [
                'first' => [Query::limit(10)->toString()],
                'second' => [Query::limit(10)->toString()],
            ],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $response['body']);

        /**
         * Test for FAILURE
         */
        foreach ([[100, -100000], [PHP_INT_MAX, 10]] as [$first, $second]) {
            $response = $this->client->call(Client::METHOD_POST, '/graphql', $headers, [
                'query' => $query,
                'variables' => [
                    'first' => [\json_encode(['method' => 'limit', 'values' => [$first]])],
                    'second' => [\json_encode(['method' => 'limit', 'values' => [$second]])],
                ],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertArrayHasKey('errors', $response['body']);
            $this->assertStringContainsString('Max query complexity', (string) $response['body']['errors'][0]['message']);
            $this->assertArrayNotHasKey('data', $response['body']);
        }
    }

    #[Group('abuseEnabled')]
    public function testRealtimeMessageLimitClosesConnection(): void
    {
        $client = new WebSocketClient('ws://appwrite.test/v1/realtime?' . \http_build_query([
            'project' => $this->getProject()['$id'],
            'channels' => ['documents'],
        ]), [
            'headers' => ['origin' => 'http://localhost'],
            'timeout' => 2,
        ]);
        $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);

        /**
         * Test for SUCCESS
         */
        $this->startCountingInOneWindow(60);
        for ($i = 0; $i < APP_LIMIT_REALTIME_MESSAGES; $i++) {
            $client->send(\json_encode(['type' => 'ping']));
            $this->assertSame('pong', \json_decode($client->receive(), true)['type'] ?? null, 'Message ' . ($i + 1) . ' is within the limit');
        }

        /**
         * Test for FAILURE
         */
        $client->send(\json_encode(['type' => 'ping']));
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type'] ?? null);
        $this->assertSame(1013, $response['data']['code'] ?? null);
        $this->assertSame('Too many messages.', $response['data']['message'] ?? null);

        try {
            $client->receive();
        } catch (ConnectionException) {
        }
        $this->assertFalse($client->isConnected(), 'A connection past the message limit is closed');
    }

    /**
     * @param array<string, mixed> $params
     */
    private function assertGuestLimited(string $method, string $path, array $params, int $limit): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '198.51.100.' . \random_int(1, 254),
        ];

        $this->startCountingInOneWindow(APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT);
        for ($i = 0; $i < $limit; $i++) {
            $response = $this->client->call($method, $path, $headers, $params);
            $this->assertNotSame(429, $response['headers']['status-code'], 'Request ' . ($i + 1) . ' is within the limit');
        }

        $response = $this->client->call($method, $path, $headers, $params);
        $this->assertSame(429, $response['headers']['status-code'], 'A guest past the limit is throttled');
    }

    /**
     * A limit counts hits in windows aligned to its period, so a count split across two windows never reaches it.
     */
    private function startCountingInOneWindow(int $period): void
    {
        $remaining = $period - \fmod(\microtime(true), $period);
        if ($remaining < self::COUNTING_SECONDS) {
            \usleep((int) \ceil(($remaining + 0.5) * 1_000_000));
        }
    }
}

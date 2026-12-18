<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia;

use Appwrite\Encryption\Withheld;
use Appwrite\Models\Project as GeneratedProject;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Filters\V28;
use Appwrite\Utopia\Response\Filters\V29;
use Appwrite\Utopia\Response\Filters\V30;
use Appwrite\Utopia\Response\Model\Document as DocumentModel;
use Appwrite\Utopia\Response\Model\Key as KeyModel;
use Appwrite\Utopia\Response\Model\MFAChallengeSecret;
use Appwrite\Utopia\Response\Model\Project as ProjectModel;
use Appwrite\Utopia\Response\Model\Provider as ProviderModel;
use Appwrite\Utopia\Response\Model\Row as RowModel;
use Appwrite\Utopia\Response\Model\Webhook as WebhookModel;
use Exception;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use ReflectionProperty;
use Swoole\Coroutine;
use Swoole\Http\Response as SwooleResponse;
use Tests\Unit\Utopia\Response\Filters\First;
use Tests\Unit\Utopia\Response\Filters\Second;
use Utopia\Database\Document;

final class ResponseTest extends TestCase
{
    protected ?Response $response = null;

    /** How often a queuedResponse() asked for its connection's queue. */
    private int $polls = 0;

    public function setUp(): void
    {
        $this->response = new Response(new SwooleResponse());
        $this->response->setModel(new Single());
        $this->response->setModel(new Lists());
        $this->response->setModel(new Nested());
    }

    public function testFilters(): void
    {
        $this->assertFalse($this->response->hasFilters());
        $this->assertEmpty($this->response->getFilters());

        $this->response->addFilter(new First());
        $this->response->addFilter(new Second());

        $this->assertTrue($this->response->hasFilters());
        $this->assertCount(2, $this->response->getFilters());

        $content = [
            'initial' => true,
            'first' => false
        ];
        $output = $this->response->applyFilters($content, 'test', raw: new Document($content));

        $this->assertArrayHasKey('initial', $output);
        $this->assertTrue($output['initial']);
        $this->assertArrayHasKey('first', $output);
        $this->assertTrue($output['first']);
        $this->assertArrayHasKey('second', $output);
        $this->assertTrue($output['second']);
        $this->assertArrayNotHasKey('deleted', $output);
    }

    public function testResponseModel(): void
    {
        $output = $this->response->output(new Document([
            'string' => 'lorem ipsum',
            'integer' => 123,
            'boolean' => true,
            'hidden' => 'secret',
            'array' => [
                'string 1',
                'string 2'
            ],
        ]), 'single');

        $this->assertArrayHasKey('string', $output);
        $this->assertArrayHasKey('integer', $output);
        $this->assertArrayHasKey('boolean', $output);
        $this->assertArrayNotHasKey('hidden', $output);
        $this->assertIsArray($output['array']);

        // test optional array
        $output = $this->response->output(new Document([
            'string' => 'lorem ipsum',
            'integer' => 123,
            'boolean' => true,
            'hidden' => 'secret',
        ]), 'single');
        $this->assertArrayHasKey('string', $output);
        $this->assertArrayHasKey('integer', $output);
        $this->assertArrayHasKey('boolean', $output);
        $this->assertArrayNotHasKey('hidden', $output);
        $this->assertArrayHasKey('array', $output);
        $this->assertNull($output['array']);

    }

    public function testResponseModelRequired(): void
    {
        $output = $this->response->output(new Document([
            'string' => 'lorem ipsum',
            'integer' => 123,
            'boolean' => true,
        ]), 'single');

        $this->assertArrayHasKey('string', $output);
        $this->assertArrayHasKey('integer', $output);
        $this->assertArrayHasKey('boolean', $output);
        $this->assertArrayHasKey('required', $output);
        $this->assertEquals('default', $output['required']);
    }

    public function testResponseModelRequiredException(): void
    {
        $this->expectException(Exception::class);
        $this->response->output(new Document([
            'integer' => 123,
            'boolean' => true,
        ]), 'single');
    }

    public function testProjectResponseCanHydrateGeneratedSdkProjectWithoutOAuth2Fields(): void
    {
        $this->response->setModel(new ProjectModel());
        $this->response->setModel(new ProviderModel());

        // The generated PHP SDK sends a response format older than 2.3.0, so its responses pass through V30, V29 and V28.
        $this->response->addFilter(new V30());
        $this->response->addFilter(new V29());
        $this->response->addFilter(new V28());

        $document = new Document([
            '$id' => 'project',
            '$createdAt' => '2026-06-19T00:00:00.000+00:00',
            '$updatedAt' => '2026-06-19T00:00:00.000+00:00',
            'name' => 'Project',
            'teamId' => 'team',
            'region' => 'default',
        ]);
        $project = $this->response->applyFilters($this->response->output($document, Response::MODEL_PROJECT), Response::MODEL_PROJECT, raw: $document);

        $project['wafEnabled'] = false;

        $provider = $this->response->output(new Document([
            'credentials' => [],
            'options' => [],
        ]), Response::MODEL_PROVIDER);
        $populatedProvider = $this->response->output(new Document([
            'credentials' => ['key' => 'secret'],
            'options' => ['from' => 'sender@example.com'],
        ]), Response::MODEL_PROVIDER);

        $this->assertInstanceOf(\stdClass::class, $project['onboarding']);
        $this->assertInstanceOf(\stdClass::class, $provider['credentials']);
        $this->assertInstanceOf(\stdClass::class, $provider['options']);
        $this->assertSame('{}', \json_encode($project['onboarding']));
        $this->assertSame('{}', \json_encode($provider['credentials']));
        $this->assertSame('{}', \json_encode($provider['options']));
        $this->assertSame(['key' => 'secret'], $populatedProvider['credentials']);
        $this->assertSame(['from' => 'sender@example.com'], $populatedProvider['options']);

        // Match the JSON round trip performed by SDK clients. Empty objects on
        // the wire decode to associative arrays in the generated PHP SDK.
        $decoded = \json_decode(\json_encode($project, JSON_THROW_ON_ERROR), true, flags: JSON_THROW_ON_ERROR);
        $generated = GeneratedProject::from($decoded);

        foreach ([
            'oAuth2ServerEnabled',
            'oAuth2ServerAuthorizationUrl',
            'oAuth2ServerScopes',
            'oAuth2ServerAuthorizationDetailsTypes',
            'oAuth2ServerAccessTokenDuration',
            'oAuth2ServerRefreshTokenDuration',
            'oAuth2ServerPublicAccessTokenDuration',
            'oAuth2ServerPublicRefreshTokenDuration',
            'oAuth2ServerConfidentialPkce',
            'oAuth2ServerVerificationUrl',
            'oAuth2ServerUserCodeLength',
            'oAuth2ServerUserCodeFormat',
            'oAuth2ServerDeviceCodeDuration',
            'oAuth2ServerDiscoveryUrl',
        ] as $key) {
            $this->assertArrayNotHasKey($key, $project);
        }

        $this->assertNull($generated->oAuth2ServerEnabled);
        $this->assertNull($generated->oAuth2ServerAuthorizationUrl);
        $this->assertNull($generated->oAuth2ServerScopes);
        $this->assertNull($generated->oAuth2ServerAuthorizationDetailsTypes);
        $this->assertNull($generated->oAuth2ServerAccessTokenDuration);
        $this->assertNull($generated->oAuth2ServerRefreshTokenDuration);
        $this->assertNull($generated->oAuth2ServerPublicAccessTokenDuration);
        $this->assertNull($generated->oAuth2ServerPublicRefreshTokenDuration);
        $this->assertNull($generated->oAuth2ServerConfidentialPkce);
        $this->assertNull($generated->oAuth2ServerVerificationUrl);
        $this->assertNull($generated->oAuth2ServerUserCodeLength);
        $this->assertNull($generated->oAuth2ServerUserCodeFormat);
        $this->assertNull($generated->oAuth2ServerDeviceCodeDuration);
        $this->assertNull($generated->oAuth2ServerDiscoveryUrl);
    }

    public function testResponseModelLists(): void
    {
        $output = $this->response->output(new Document([
            'singles' => [
                new Document([
                    'string' => 'lorem ipsum',
                    'integer' => 123,
                    'boolean' => true,
                    'hidden' => 'secret'
                ])
            ],
            'hidden' => 'secret',
        ]), 'lists');

        $this->assertArrayHasKey('singles', $output);
        $this->assertArrayNotHasKey('hidden', $output);
        $this->assertCount(1, $output['singles']);

        $single = $output['singles'][0];
        $this->assertArrayHasKey('string', $single);
        $this->assertArrayHasKey('integer', $single);
        $this->assertArrayHasKey('boolean', $single);
        $this->assertArrayHasKey('required', $single);
        $this->assertArrayNotHasKey('hidden', $single);
    }

    public function testChallengeCodeIsHiddenWithCredentials(): void
    {
        $this->response->setModel(new MFAChallengeSecret());
        $challenge = new Document([
            '$id' => 'challenge',
            '$createdAt' => '2026-01-01T00:00:00.000+00:00',
            'userId' => 'user',
            'expire' => '2026-01-01T00:15:00.000+00:00',
            'code' => '446372',
        ]);

        $output = $this->response->output(clone $challenge, Response::MODEL_MFA_CHALLENGE_SECRET);
        $this->assertSame('446372', $output['code']);

        // A caller that may read users but not change them (users.read without users.write)
        // must not receive a code that passes the user's second factor.
        $this->response->setHideCredentials(true);
        $output = $this->response->output(clone $challenge, Response::MODEL_MFA_CHALLENGE_SECRET);
        $this->assertSame('', $output['code']);
        $this->assertSame('challenge', $output['$id']);
    }

    public function testResponseModelNested(): void
    {
        $output = $this->response->output(new Document([
            'lists' => new Document([
                'singles' => [
                    new Document([
                        'string' => 'lorem ipsum',
                        'integer' => 123,
                        'boolean' => true,
                        'hidden' => 'secret'
                    ])
                ],
                'hidden' => 'secret',
            ]),
            'single' => new Document([
                'string' => 'lorem ipsum',
                'integer' => 123,
                'boolean' => true,
                'hidden' => 'secret'
            ]),
            'hidden' => 'secret',
        ]), 'nested');

        $this->assertArrayHasKey('lists', $output);
        $this->assertArrayHasKey('single', $output);
        $this->assertArrayNotHasKey('hidden', $output);
        $this->assertCount(1, $output['lists']['singles']);


        $single = $output['single'];
        $this->assertArrayHasKey('string', $single);
        $this->assertArrayHasKey('integer', $single);
        $this->assertArrayHasKey('boolean', $single);
        $this->assertArrayHasKey('required', $single);
        $this->assertArrayNotHasKey('hidden', $single);

        $singleFromArray = $output['lists']['singles'][0];
        $this->assertArrayHasKey('string', $singleFromArray);
        $this->assertArrayHasKey('integer', $singleFromArray);
        $this->assertArrayHasKey('boolean', $singleFromArray);
        $this->assertArrayHasKey('required', $single);
        $this->assertArrayNotHasKey('hidden', $singleFromArray);
    }

    public function testShowSensitiveRestoresPreviousState(): void
    {
        $isShowingSensitive = new ReflectionProperty(Response::class, 'showSensitive');

        $this->assertFalse($isShowingSensitive->getValue($this->response));

        $payload = $this->response->showSensitive(function () use ($isShowingSensitive) {
            return [
                'outer' => $isShowingSensitive->getValue($this->response),
                'inner' => $this->response->showSensitive(fn () => [
                    'state' => $isShowingSensitive->getValue($this->response),
                ]),
                'afterInner' => $isShowingSensitive->getValue($this->response),
            ];
        });

        $this->assertTrue($payload['outer']);
        $this->assertTrue($payload['inner']['state']);
        $this->assertTrue($payload['afterInner']);
        $this->assertFalse($isShowingSensitive->getValue($this->response));
    }

    /**
     * @param array<int, Document> $attributes
     */
    private function collectionDocument(array $attributes): Document
    {
        return new Document([
            '$id' => 'col',
            '$createdAt' => '2026-08-14T00:00:00.000+00:00',
            '$updatedAt' => '2026-08-14T00:00:00.000+00:00',
            '$permissions' => [],
            'databaseId' => 'db',
            'name' => 'Collection',
            'enabled' => true,
            'documentSecurity' => false,
            'attributes' => $attributes,
            'indexes' => [],
            'bytesMax' => 0,
            'bytesUsed' => 0,
        ]);
    }

    private function schemaAttribute(string $key, mixed $type): Document
    {
        return new Document([
            '$id' => $key,
            '$createdAt' => '2026-08-14T00:00:00.000+00:00',
            '$updatedAt' => '2026-08-14T00:00:00.000+00:00',
            'key' => $key,
            'type' => $type,
            'status' => 'available',
            'error' => '',
            'required' => false,
            'array' => false,
        ]);
    }

    public function testCollectionOutputMatchesStringAndEnumSchemaTypes(): void
    {
        $stringTypes = $this->response->output($this->collectionDocument([
            $this->schemaAttribute('name', 'string'),
            $this->schemaAttribute('count', 'integer'),
            $this->schemaAttribute('total', 'bigint'),
            $this->schemaAttribute('body', 'mediumtext'),
            $this->schemaAttribute('notes', 'longtext'),
            $this->schemaAttribute('title', 'varchar'),
            $this->schemaAttribute('legacyTotal', 'biginteger'),
        ]), Response::MODEL_COLLECTION);

        $this->assertSame('string', $stringTypes['attributes'][0]['type']);
        $this->assertSame('integer', $stringTypes['attributes'][1]['type']);
        $this->assertSame('bigint', $stringTypes['attributes'][2]['type']);
        $this->assertSame('mediumtext', $stringTypes['attributes'][3]['type']);
        $this->assertSame('longtext', $stringTypes['attributes'][4]['type']);
        $this->assertSame('varchar', $stringTypes['attributes'][5]['type']);
        $this->assertSame('bigint', $stringTypes['attributes'][6]['type']);

        $enumTypes = $this->response->output($this->collectionDocument([
            $this->schemaAttribute('total', \Utopia\Query\Schema\ColumnType::BigInteger),
            $this->schemaAttribute('body', \Utopia\Query\Schema\ColumnType::MediumText),
            $this->schemaAttribute('count', \Utopia\Query\Schema\ColumnType::Integer),
        ]), Response::MODEL_COLLECTION);

        $this->assertSame('bigint', $enumTypes['attributes'][0]['type']);
        $this->assertSame('mediumtext', $enumTypes['attributes'][1]['type']);
        $this->assertSame('integer', $enumTypes['attributes'][2]['type']);
    }

    public function testTableOutputMatchesNumericColumnTypes(): void
    {
        $table = new Document([
            '$id' => 'tbl',
            '$createdAt' => '2026-08-14T00:00:00.000+00:00',
            '$updatedAt' => '2026-08-14T00:00:00.000+00:00',
            '$permissions' => [],
            'databaseId' => 'db',
            'name' => 'Table',
            'enabled' => true,
            'documentSecurity' => false,
            'attributes' => [
                $this->schemaAttribute('integer_field', 'integer'),
                $this->schemaAttribute('bigint_field', 'bigint'),
            ],
            'indexes' => [],
            'bytesMax' => 0,
            'bytesUsed' => 0,
        ]);

        $output = $this->response->output($table, Response::MODEL_TABLE);

        $this->assertSame('integer', $output['columns'][0]['type']);
        $this->assertSame('bigint', $output['columns'][1]['type']);
    }

    /**
     * @return \Iterator<string, array{string, string}>
     */
    public static function dispositionNames(): \Iterator
    {
        yield 'plain' => ['logo.png', 'attachment; filename="logo.png"; filename*=UTF-8\'\'logo.png'];
        yield 'quotes and separators' => ['a"b\\c;d.txt', 'attachment; filename="abcd.txt"; filename*=UTF-8\'\'a%22b%5Cc%3Bd.txt'];
        yield 'control characters' => ["a\r\nb\tc.html", 'attachment; filename="abc.html"; filename*=UTF-8\'\'a%0D%0Ab%09c.html'];
        yield 'unicode' => ['café.txt', 'attachment; filename="caf_.txt"; filename*=UTF-8\'\'caf%C3%A9.txt'];
        yield 'empty' => ['', 'attachment; filename="download"; filename*=UTF-8\'\'download'];
    }

    #[DataProvider('dispositionNames')]
    public function testSetContentDisposition(string $name, string $expected): void
    {
        $this->response->setContentDisposition(Response::DISPOSITION_ATTACHMENT, $name);

        $this->assertSame([$expected], $this->response->getHeaders()['content-disposition']);
    }

    /**
     * A response whose connection reports the queue sizes given, in order,
     * over a Swoole response that accepts every write.
     *
     * @param list<int|false|null> $queues
     */
    private function queuedResponse(array $queues, ?SwooleResponse $swoole = null): Response
    {
        $swoole ??= $this->createStub(SwooleResponse::class);
        if ($swoole instanceof \PHPUnit\Framework\MockObject\Stub) {
            $swoole->method('write')->willReturn(true);
        }

        $poll = function (): void {
            $this->polls++;
        };

        return new class ($swoole, $queues, $poll) extends Response {
            /** @param list<int|false|null> $queues */
            public function __construct(SwooleResponse $swoole, private array $queues, private \Closure $poll)
            {
                parent::__construct($swoole);
            }

            protected function queued(): int|false|null
            {
                ($this->poll)();

                return \count($this->queues) > 1 ? \array_shift($this->queues) : $this->queues[0];
            }
        };
    }

    private function inCoroutine(callable $test): void
    {
        $error = null;
        Coroutine\run(static function () use ($test, &$error): void {
            try {
                $test();
            } catch (\Throwable $e) {
                $error = $e;
            }
        });
        if ($error !== null) {
            throw $error;
        }
    }

    #[RunInSeparateProcess]
    public function testWriteDoesNotAskTheServerUntilTheLimitIsWritten(): void
    {
        $this->inCoroutine(function (): void {
            $response = $this->queuedResponse([Response::$sendQueueLimit + 1]);

            $this->assertTrue($response->write(\str_repeat('a', Response::$sendQueueLimit - 1)));
            $this->assertSame(0, $this->polls);
        });
    }

    #[RunInSeparateProcess]
    public function testWriteWaitsForAClientToDrainItsQueue(): void
    {
        $interval = Response::$sendPollInterval;
        Response::$sendPollInterval = 0.001;
        try {
            $this->inCoroutine(function (): void {
                $over = Response::$sendQueueLimit + 1;
                $response = $this->queuedResponse([$over, $over, $over, 0]);

                $this->assertTrue($response->write(\str_repeat('a', Response::$sendQueueLimit)));
                $this->assertSame(4, $this->polls);

                // A drained queue starts the count again.
                $this->assertTrue($response->write('a'));
                $this->assertSame(4, $this->polls);
            });
        } finally {
            Response::$sendPollInterval = $interval;
        }
    }

    #[RunInSeparateProcess]
    public function testWriteClosesAConnectionThatStopsReading(): void
    {
        $interval = Response::$sendPollInterval;
        $timeout = Response::$sendTimeout;
        Response::$sendPollInterval = 0.001;
        Response::$sendTimeout = 0.01;
        try {
            $this->inCoroutine(function (): void {
                $swoole = $this->createMock(SwooleResponse::class);
                $swoole->method('write')->willReturn(true);
                $swoole->expects($this->once())->method('close');
                $response = $this->queuedResponse([Response::$sendQueueLimit + 1], $swoole);

                $this->assertFalse($response->write(\str_repeat('a', Response::$sendQueueLimit)));
            });
        } finally {
            Response::$sendPollInterval = $interval;
            Response::$sendTimeout = $timeout;
        }
    }

    #[RunInSeparateProcess]
    public function testWriteKeepsWaitingWhileTheClientReadsSlowly(): void
    {
        $interval = Response::$sendPollInterval;
        $timeout = Response::$sendTimeout;
        Response::$sendPollInterval = 0.001;
        Response::$sendTimeout = 0.0025;
        try {
            $this->inCoroutine(function (): void {
                $limit = Response::$sendQueueLimit;
                // Each poll the queue shrinks a little: longer in all than the timeout, but never stalled.
                $queues = [$limit + 7, $limit + 6, $limit + 5, $limit + 4, $limit + 3, $limit + 2, $limit + 1, $limit];
                $swoole = $this->createMock(SwooleResponse::class);
                $swoole->method('write')->willReturn(true);
                $swoole->expects($this->never())->method('close');
                $response = $this->queuedResponse($queues, $swoole);

                $this->assertTrue($response->write(\str_repeat('a', $limit)));
            });
        } finally {
            Response::$sendPollInterval = $interval;
            Response::$sendTimeout = $timeout;
        }
    }

    #[RunInSeparateProcess]
    public function testWriteReportsAConnectionThatIsGone(): void
    {
        $interval = Response::$sendPollInterval;
        Response::$sendPollInterval = 0.001;
        try {
            $this->inCoroutine(function (): void {
                $response = $this->queuedResponse([Response::$sendQueueLimit + 1, false]);

                $this->assertFalse($response->write(\str_repeat('a', Response::$sendQueueLimit)));
            });
        } finally {
            Response::$sendPollInterval = $interval;
        }
    }

    #[RunInSeparateProcess]
    public function testWriteWithoutAServerToAskDoesNotWait(): void
    {
        $this->inCoroutine(function (): void {
            $response = $this->queuedResponse([null]);

            $this->assertTrue($response->write(\str_repeat('a', Response::$sendQueueLimit)));
            $this->assertSame(1, $this->polls);
        });
    }

    public function testWriteOutsideACoroutineDoesNotWait(): void
    {
        $response = $this->queuedResponse([Response::$sendQueueLimit + 1]);

        $this->assertTrue($response->write(\str_repeat('a', Response::$sendQueueLimit)));
        $this->assertSame(0, $this->polls);
    }

    public function testSendStopsAtTheFirstWriteTheClientCannotTake(): void
    {
        $swoole = $this->createMock(SwooleResponse::class);
        $swoole->expects($this->once())->method('write')->willReturn(false);
        $swoole->expects($this->never())->method('end');
        $response = new Response($swoole);

        $response->send(\str_repeat('a', Response::CHUNK_SIZE * 3));
    }

    /**
     * A value that did not decrypt is never output: each model gives its default in its place.
     */
    public function testAWithheldValueIsNeverOutput(): void
    {
        $this->response->setModel(new ProjectModel());
        $this->response->setModel(new ProviderModel());
        $this->response->setModel(new KeyModel());
        $this->response->setModel(new WebhookModel());
        $withheld = new Withheld('{"data":"c2VjcmV0","iv":"00","tag":"00","key":"42:1"}');
        $now = '2026-06-19T00:00:00.000+00:00';

        $outputs = [
            'project' => $this->response->output(new Document(['$id' => 'project', '$createdAt' => $now, '$updatedAt' => $now, 'name' => 'Project', 'teamId' => 'team', 'region' => 'default', 'smtp' => $withheld, 'oAuthProviders' => $withheld]), Response::MODEL_PROJECT),
            'provider' => $this->response->output(new Document(['$id' => 'provider', '$createdAt' => $now, '$updatedAt' => $now, 'name' => 'SMS', 'provider' => 'twilio', 'enabled' => true, 'type' => 'sms', 'credentials' => $withheld, 'options' => []]), Response::MODEL_PROVIDER),
            'key' => $this->response->output(new Document(['$id' => 'key', '$createdAt' => $now, '$updatedAt' => $now, 'name' => 'Key', 'scopes' => [], 'sdks' => [], 'secret' => $withheld]), Response::MODEL_KEY),
            'webhook' => $this->response->output(new Document(['$id' => 'webhook', '$createdAt' => $now, '$updatedAt' => $now, 'name' => 'Hook', 'url' => 'https://example.com', 'events' => [], 'httpUser' => 'user', 'httpPass' => $withheld, 'signatureKey' => 'signature']), Response::MODEL_WEBHOOK),
        ];

        $encoded = \json_encode($outputs, JSON_THROW_ON_ERROR);
        $this->assertStringNotContainsString('c2VjcmV0', $encoded);
        $this->assertStringNotContainsString('Withheld', \serialize($outputs));
        $this->assertSame('', $outputs['project']['smtpPassword']);
        $this->assertFalse($outputs['project']['smtpEnabled']);
        $this->assertSame('', $outputs['key']['secret']);
        $this->assertSame('signature', $outputs['webhook']['secret']);
    }

    public static function anyModels(): \Iterator
    {
        yield 'document' => [Response::MODEL_DOCUMENT];
        yield 'row' => [Response::MODEL_ROW];
    }

    /**
     * Document and row responses return related documents as they are: a value that did not decrypt
     * is never output there either, at any depth.
     */
    #[DataProvider('anyModels')]
    public function testAWithheldValueInARelatedDocumentIsNeverOutput(string $model): void
    {
        $this->response->setModel(new DocumentModel());
        $this->response->setModel(new RowModel());
        $stored = '{"data":"c2VjcmV0","iv":"00","tag":"00","key":"42:1"}';
        $author = new Document(['$id' => 'author', 'name' => 'Ada', 'secret' => new Withheld($stored)]);
        $document = new Document([
            '$id' => 'post',
            'title' => 'Post',
            'secret' => new Withheld($stored),
            'author' => $author,
            'comments' => [new Document(['$id' => 'comment', 'body' => 'Hi', 'secret' => new Withheld($stored), 'author' => clone $author])],
        ]);

        $output = $this->response->output($document, $model);

        $this->assertStringNotContainsString('c2VjcmV0', \json_encode($output, JSON_THROW_ON_ERROR));
        $this->assertStringNotContainsString('Withheld', \serialize($output));
        $this->assertArrayNotHasKey('secret', $output);
        $this->assertSame(['$id' => 'author', 'name' => 'Ada'], \array_intersect_key($output['author'], ['$id' => 0, 'name' => 0, 'secret' => 0]));
        $this->assertArrayNotHasKey('secret', $output['comments'][0]);
        $this->assertArrayNotHasKey('secret', $output['comments'][0]['author']);
        // output() works on a deep clone: the caller's document keeps every withheld value, at every depth
        $this->assertInstanceOf(Withheld::class, $document->getAttribute('secret'));
        $this->assertInstanceOf(Withheld::class, $document->getAttribute('author')->getAttribute('secret'));
        $this->assertInstanceOf(Withheld::class, $document->getAttribute('comments')[0]->getAttribute('secret'));
        $this->assertInstanceOf(Withheld::class, $document->getAttribute('comments')[0]->getAttribute('author')->getAttribute('secret'));
        $this->assertSame($stored, $document->getAttribute('comments')[0]->getAttribute('author')->getAttribute('secret')->getStored());
    }
}

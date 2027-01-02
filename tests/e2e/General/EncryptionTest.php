<?php

declare(strict_types=1);

namespace Tests\E2E\General;

use Appwrite\Auth\EncryptionKey;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Platform\Tasks\Encryption;
use CURLFile;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Support\Projects\ProjectDatabase;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Storage\Cipher;
use Utopia\System\System;

/**
 * The `encryption` command, on values stored under the server key as they were before project keys.
 * What it rewrites, row by row, is covered by Tests\Unit\Encryption\RewriterTest, and which cached keys --purge
 * deletes by Tests\Unit\Encryption\CachePurgeTest. File rotation cases are in Tests\Unit\Encryption\FileRewriterTest.
 */
final class EncryptionTest extends Scope
{
    use ProjectCustom;
    use ProjectDatabase;
    use SideServer;

    private const string MOVE = '--to=' . Encryption::TO_PROJECT_KEYS;

    public function testMoveOneProject(): void
    {
        $project = $this->getProject(true);
        $other = $this->getProject(true);
        $this->store($project, 'one');
        $this->store($other, 'two');
        $before = $this->stored($project);
        $untouched = $this->stored($other);

        // Test for SUCCESS: a dry run counts and writes nothing
        [$code, $output] = $this->execute([self::MOVE, '--projectId=' . $project['$id']]);
        $this->assertSame(0, $code, $output);
        $this->assertStringContainsString('Found 2 values without a project key', $output);
        $this->assertSame($before, $this->stored($project));

        // Test for SUCCESS: with --commit both values move onto the project's key, and still read the same
        [$code, $output] = $this->execute([self::MOVE, '--projectId=' . $project['$id'], '--commit=true', '--pause=0']);
        $this->assertSame(0, $code, $output);
        $this->assertStringContainsString('Moved 2 values without a project key', $output);
        $stored = $this->stored($project);
        foreach (['httpPass', 'value'] as $attribute) {
            $this->assertSame($stored['sequence'] . ':1', \json_decode((string) $stored[$attribute], true)['key'] ?? null, $attribute);
        }
        $this->assertSame(['httpPass' => 'one', 'value' => 'one'], $this->read($project));
        $this->assertSame($untouched, $this->stored($other));

        // Test for SUCCESS: nothing is left for a second run
        [$code, $output] = $this->execute([self::MOVE, '--projectId=' . $project['$id'], '--commit=true']);
        $this->assertSame(0, $code, $output);
        $this->assertStringContainsString('Moved 0 values without a project key', $output);
        $this->assertSame($stored, $this->stored($project));
    }

    public function testMoveAfterAProject(): void
    {
        $done = $this->getProject(true);
        $next = $this->getProject(true);
        $this->store($done, 'one');
        $this->store($next, 'two');
        $before = $this->stored($done);

        // Test for SUCCESS: the project it names is not walked again, the one created after it is
        [, $output] = $this->execute([self::MOVE, '--after=' . $done['$id'], '--commit=true', '--pause=0']);

        // The exit code is not checked: the walk covers whatever other tests created since, keyless or not
        $this->assertStringNotContainsString('Project console done', $output);
        $this->assertStringContainsString('Project ' . $next['$id'] . ' done, 2 values', $output);
        $this->assertSame($before, $this->stored($done));
        $this->assertSame(['httpPass' => 'two', 'value' => 'two'], $this->read($next));
        $this->assertArrayHasKey('key', \json_decode((string) $this->stored($next)['value'], true));
    }

    public function testMoveFailsWhenValuesAreLeft(): void
    {
        $project = $this->getProject(true);
        $this->store($project, 'one');
        $this->overwrite($project, 'variables', 'variable', ['value' => 'plain']);

        // Test for FAILURE: the rest moves, and the run tells of the row it skipped
        [$code, $output] = $this->execute([self::MOVE, '--projectId=' . $project['$id'], '--commit=true']);

        $this->assertSame(1, $code, $output);
        $this->assertStringContainsString('variables/variable: value does not decrypt, skipped', $output);
        $this->assertStringContainsString('Moved 1 values without a project key, not complete', $output);
        $this->assertStringContainsString('1 rows were skipped, nothing in them was moved: variables 1.', $output);
        $this->assertSame('plain', $this->stored($project)['value']);
    }

    public function testMoveRefusesAProjectWithoutAKey(): void
    {
        $project = $this->getProject(true);
        $this->store($project, 'one');
        $this->overwrite($project, 'projects', $project['$id'], ['encryptionKeyVersion' => 0]);
        $before = $this->stored($project);

        // Test for FAILURE
        [$code, $output] = $this->execute([self::MOVE, '--projectId=' . $project['$id'], '--commit=true']);

        $this->assertSame(1, $code, $output);
        $this->assertStringContainsString('1 projects have no key, nothing of theirs was moved: ' . $project['$id'], $output);
        $this->assertSame($before, $this->stored($project));
    }

    public function testMoveRefusesOptions(): void
    {
        $project = $this->getProject(true);
        $abroad = $this->getProject(true);
        $this->store($project, 'one');
        $this->store($abroad, 'two');
        $this->overwrite($abroad, 'projects', $abroad['$id'], ['region' => 'elsewhere']);
        $before = [$this->stored($project), $this->stored($abroad)];

        // Test for FAILURE
        foreach ([
            'given to --projectId was not found' => [self::MOVE, '--projectId=missing'],
            'is in region elsewhere, not' => [self::MOVE, '--projectId=' . $abroad['$id']],
            'Give --after or --projectId, not both' => [self::MOVE, '--projectId=' . $project['$id'], '--after=' . $project['$id']],
            '--projectId needs --to=project-keys' => ['--projectId=' . $project['$id']],
            'Project missing not found' => [self::MOVE, '--after=missing'],
            '--to=project-keys moves documents only' => [self::MOVE, '--only=files'],
        ] as $message => $options) {
            [$code, $output] = $this->execute([...$options, '--commit=true']);
            $this->assertSame(1, $code, $message . ': ' . $output);
            $this->assertStringContainsString($message, $output);
        }

        $this->assertSame($before, [$this->stored($project), $this->stored($abroad)]);
    }

    public function testRotateFiles(): void
    {
        $project = $this->getProject(true);
        $headers = ['x-appwrite-project' => $project['$id'], 'x-appwrite-key' => $project['apiKey']];
        $source = __DIR__ . '/../../resources/logo.png';
        $contents = (string) \file_get_contents($source);

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', ['content-type' => 'application/json', ...$headers], [
            'bucketId' => Id::unique(),
            'name' => 'Rotation',
            'encryption' => false,
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);
        $files = '/storage/buckets/' . $bucket['body']['$id'] . '/files';
        $file = $this->client->call(Client::METHOD_POST, $files, ['content-type' => 'multipart/form-data', ...$headers], [
            'fileId' => Id::unique(),
            'file' => new CURLFile($source, 'image/png', 'logo.png'),
        ]);
        $this->assertSame(201, $file['headers']['status-code']);

        $sequence = $this->withFactory(fn ($factory) => $this->database($factory, $project, 'buckets')->getDocument('buckets', $bucket['body']['$id'])->getSequence());
        $collection = 'bucket_' . $sequence;
        $raw = fn (): Document => $this->withFactory(function ($factory) use ($project, $collection, $file): Document {
            $database = $this->database($factory, $project, $collection);

            return $database->getAdapter()->getDocument($database->getCollection($collection), $file['body']['$id']);
        });

        // Store the file under a server key envelope, marked as an older key version
        $cipher = Cipher::generate();
        $data = $cipher->encrypt($contents, 0, true);
        $this->assertNotFalse(\file_put_contents((string) $raw()->getAttribute('path'), $data));
        $this->overwrite($project, $collection, $file['body']['$id'], [
            'openSSLCipher' => Cipher::NAME,
            'openSSLVersion' => '0',
            'sizeActual' => \strlen($data),
            'metadata' => (string) \json_encode(['encryption' => [
                'key' => \base64_encode($cipher->wrap(EncryptionKey::current())),
                'version' => EncryptionKey::version(),
            ]]),
        ]);

        // Test for SUCCESS: a dry run counts and writes nothing
        [$code, $output] = $this->execute(['--only=files']);
        $this->assertSame(0, $code, $output);
        $this->assertStringContainsString('Project ' . $project['$id'] . ' done, 1 documents', $output);
        $this->assertSame('0', $raw()->getAttribute('openSSLVersion'));

        // Test for SUCCESS: with --commit the file moves to the current version and still downloads
        [$code, $output] = $this->execute(['--only=files', '--commit=true', '--pause=0']);
        $this->assertSame(0, $code, $output);
        $this->assertStringContainsString('Project ' . $project['$id'] . ' done, 1 documents', $output);
        $this->assertSame(EncryptionKey::version(), (string) $raw()->getAttribute('openSSLVersion'));

        $download = $this->client->call(Client::METHOD_GET, $files . '/' . $file['body']['$id'] . '/download', $headers);
        $this->assertSame(200, $download['headers']['status-code']);
        $this->assertSame($contents, $download['body']);
    }

    public function testPurge(): void
    {
        $project = $this->getProject(true);
        $this->store($project, 'one');
        $values = $this->read($project);
        $id = \uniqid('purge');
        $purged = ['default-cache-e2e:appwrite:_1::collection:users:' . $id, 'default-cache:e2e:_1::database:7:collection:' . $id];
        $kept = ['default-cache-e2e:appwrite:_1::collection:_metadata:' . $id, $purged[1] . ':version'];

        $this->withCached([...$purged, ...$kept], function (\Redis $redis) use ($project, $values, $id, $purged, $kept): void {
            // Test for SUCCESS: a dry run counts and deletes nothing
            [$code, $output] = $this->execute(['--purge=true']);
            $this->assertSame(0, $code, $output);
            $this->assertStringContainsString('users: ', $output);
            $this->assertStringContainsString('row lists: ', $output);
            $this->assertStringNotContainsString($id, $output);
            $this->assertStringNotContainsString('cached-value', $output);
            $this->assertSame(4, $redis->exists(...$purged, ...$kept));

            // Test for SUCCESS: --pattern leaves the other kind
            [$code, $output] = $this->execute(['--purge=true', '--commit=true', '--pattern=lists']);
            $this->assertSame(0, $code, $output);
            $this->assertSame([1, 0], [$redis->exists($purged[0]), $redis->exists($purged[1])]);

            // Test for SUCCESS: with --commit the rest goes, and rows still read the same
            [$code, $output] = $this->execute(['--purge=true', '--commit=true']);
            $this->assertSame(0, $code, $output);
            $this->assertSame(0, $redis->exists(...$purged));
            $this->assertSame(2, $redis->exists(...$kept));
            $this->assertSame($values, $this->read($project));
        });
    }

    public function testPurgeUnderANamespace(): void
    {
        $key = 'e2e:default-cache-e2e:appwrite:_1::collection:users:' . \uniqid('purge');

        $this->withCached([$key], function (\Redis $redis) use ($key): void {
            // Test for FAILURE: a prefix it does not know is not taken for an empty cache
            [$code, $output] = $this->execute(['--purge=true', '--commit=true']);
            $this->assertSame(1, $code, $output);
            $this->assertStringContainsString('1 keys look like cached rows behind a prefix that is not known', $output);
            $this->assertSame(1, $redis->exists($key));

            // Test for SUCCESS
            [$code, $output] = $this->execute(['--purge=true', '--commit=true'], ['_APP_CACHE_NAMESPACE' => 'e2e:']);
            $this->assertSame(0, $code, $output);
            $this->assertSame(0, $redis->exists($key));
        });
    }

    public function testPurgeRefusesOptions(): void
    {
        $key = 'default-cache-e2e:appwrite:_1::collection:users:' . \uniqid('purge');

        $this->withCached([$key], function (\Redis $redis) use ($key): void {
            // Test for FAILURE
            foreach ([
                ['--purge does not re-encrypt', ['--purge=true', '--after=some-project'], []],
                ['--purge does not re-encrypt', ['--purge=true', '--projectId=some-project'], []],
                ['--purge does not re-encrypt', ['--purge=true', '--only=documents'], []],
                ['--purge does not re-encrypt', ['--purge=true', self::MOVE], []],
                ['--pattern needs --purge', ['--pattern=documents'], []],
                ['No cache server was given', ['--purge=true'], ['_APP_CONNECTIONS_CACHE' => 'cache=redis://another-server:6379']],
            ] as [$message, $options, $environment]) {
                [$code, $output] = $this->execute([...$options, '--commit=true'], $environment);
                $this->assertSame(1, $code, $message . ': ' . $output);
                $this->assertStringContainsString($message, $output);
            }

            $this->assertSame(1, $redis->exists($key));
        });
    }

    /**
     * Run a test with these keys in the cache, as entries of an older release.
     *
     * @param list<string> $keys
     * @param callable(\Redis): void $callback
     */
    private function withCached(array $keys, callable $callback): void
    {
        $redis = new \Redis();
        $redis->connect(System::getEnv('_APP_REDIS_HOST', 'redis'), (int) System::getEnv('_APP_REDIS_PORT', '6379'));
        $password = System::getEnv('_APP_REDIS_PASS', '');
        if ($password !== '') {
            $redis->auth(\array_values(\array_filter([System::getEnv('_APP_REDIS_USER', ''), $password])));
        }

        try {
            foreach ($keys as $key) {
                $redis->hSet($key, 'field', 'cached-value');
            }
            $callback($redis);
        } finally {
            $redis->del($keys);
        }
    }

    /**
     * @param list<string> $options
     * @param array<string, string> $environment
     * @return array{0: int, 1: string} The exit code and everything the command printed
     */
    private function execute(array $options, array $environment = []): array
    {
        $command = new Command('env');
        foreach ($environment as $name => $value) {
            $command->argument($name . '=' . $value);
        }
        $command->argument('encryption');
        foreach ($options as $option) {
            $command->argument($option);
        }

        $stdout = $stderr = '';
        $code = Console::execute($command, '', $stdout, $stderr, 120);

        return [$code, $stdout . $stderr];
    }

    /**
     * Give the project's webhook a password and the project a variable, both under the server key.
     *
     * @param array<string, mixed> $project
     */
    private function store(array $project, string $plain): void
    {
        $this->withFactory(fn ($factory) => $this->database($factory, $project, 'variables')->createDocument('variables', new Document([
            '$id' => 'variable',
            'resourceType' => 'project',
            'key' => 'KEY',
            'value' => $plain,
        ])));
        $this->overwrite($project, 'variables', 'variable', ['value' => $this->legacy($plain)]);
        $this->overwrite($project, 'webhooks', $project['webhookId'], ['httpPass' => $this->legacy($plain)]);
    }

    /**
     * Change a stored row as it is, past every filter.
     *
     * @param array<string, mixed> $project
     * @param array<string, mixed> $attributes
     */
    private function overwrite(array $project, string $collection, string $id, array $attributes): void
    {
        $this->withFactory(function ($factory) use ($project, $collection, $id, $attributes): void {
            $database = $this->database($factory, $project, $collection);
            $adapter = $database->getAdapter();
            $definition = $database->getCollection($collection);
            $adapter->updateDocument($definition, $id, new Document([...$adapter->getDocument($definition, $id)->getArrayCopy(), ...$attributes]), true);
            $database->purgeCachedDocument($collection, $id);
        });
    }

    /**
     * The project's internal ID and its two values as the columns hold them.
     *
     * @param array<string, mixed> $project
     * @return array<string, mixed>
     */
    private function stored(array $project): array
    {
        return $this->withFactory(function ($factory) use ($project): array {
            $raw = function (string $collection, string $id) use ($factory, $project): Document {
                $database = $this->database($factory, $project, $collection);

                return $database->getAdapter()->getDocument($database->getCollection($collection), $id);
            };

            return [
                'sequence' => $raw('projects', $project['$id'])->getSequence(),
                'httpPass' => $raw('webhooks', $project['webhookId'])->getAttribute('httpPass'),
                'value' => $raw('variables', 'variable')->getAttribute('value'),
            ];
        });
    }

    /**
     * The project's two values as a server reads them.
     *
     * @param array<string, mixed> $project
     * @return array<string, mixed>
     */
    private function read(array $project): array
    {
        return $this->withFactory(fn ($factory): array => [
            'httpPass' => $this->database($factory, $project, 'webhooks')->getDocument('webhooks', $project['webhookId'])->getAttribute('httpPass'),
            'value' => $this->database($factory, $project, 'variables')->getDocument('variables', 'variable')->getAttribute('value'),
        ]);
    }

    /**
     * @param array<string, mixed> $project
     */
    private function database(mixed $factory, array $project, string $collection): Database
    {
        $platform = $factory->platform();

        return \in_array($collection, ['variables', 'buckets'], true) || \str_starts_with($collection, 'bucket_') ? $factory->project($platform->getDocument('projects', $project['$id'])) : $platform;
    }

    /**
     * A value as the encrypt filter stored it before project keys: under the server key, without `key`.
     */
    private function legacy(string $plain): string
    {
        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;
        $data = OpenSSL::encrypt($plain, OpenSSL::CIPHER_AES_128_GCM, EncryptionKey::current(), 0, $iv, $tag);

        return (string) \json_encode(['data' => $data, 'method' => OpenSSL::CIPHER_AES_128_GCM, 'iv' => \bin2hex($iv), 'tag' => \bin2hex($tag ?? ''), 'version' => EncryptionKey::version()], JSON_UNESCAPED_SLASHES);
    }
}

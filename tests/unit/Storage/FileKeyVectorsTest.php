<?php

declare(strict_types=1);

namespace Tests\Unit\Storage;

use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Extend\Exception;
use Appwrite\Storage\Encryption;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

/**
 * Encryption::cipher() against the shared file-key vectors, which Rust storage reads too.
 */
final class FileKeyVectorsTest extends TestCase
{
    private const string FIXTURE = __DIR__ . '/../../resources/encryption/file-key-vectors.json';

    private const string VARIABLE = '_APP_OPENSSL_KEY_V3';

    private string|false $environment = false;

    private Keys $projectKeys;

    protected function setUp(): void
    {
        $fixture = self::fixture();

        $this->environment = \getenv(self::VARIABLE);
        \putenv(self::VARIABLE . '=' . $fixture['masterKey']['value']);

        $dbForPlatform = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('filekeys')
            ->setAuthorization(new Authorization());
        $dbForPlatform->create();

        $schema = (include __DIR__ . '/../../../app/config/collections.php')['console']['projectKeys'];
        $dbForPlatform->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $schema['attributes'],
            indexes: $schema['indexes'],
        ));

        foreach ($fixture['projectKeys'] as $row) {
            $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->createDocument('projectKeys', new Document([
                '$id' => $row['projectInternalId'] . '-' . $row['version'],
                'projectInternalId' => $row['projectInternalId'],
                'projectId' => 'project' . $row['projectInternalId'],
                'version' => $row['version'],
                'wrappedKey' => $row['wrappedKey'],
                'wrapper' => $row['wrapper'],
                'wrapperVersion' => $row['wrapperVersion'],
                'algorithm' => Keys::ALGORITHM,
                'status' => Keys::STATUS_ACTIVE,
                'retiredAt' => null,
            ])));
        }

        $this->projectKeys = new Keys($dbForPlatform, new Env());
    }

    protected function tearDown(): void
    {
        \putenv($this->environment === false ? self::VARIABLE : self::VARIABLE . '=' . $this->environment);
    }

    public function testAProjectKeyRowUnwrapsToItsKey(): void
    {
        foreach (self::fixture()['projectKeys'] as $row) {
            $project = new Document(['$id' => 'project' . $row['projectInternalId'], '$sequence' => $row['projectInternalId']]);

            $this->assertSame($row['key'], \bin2hex($this->projectKeys->get($project, $row['version'])));
        }
    }

    public static function vectors(): \Iterator
    {
        foreach (self::fixture()['vectors'] as $vector) {
            yield $vector['name'] => [$vector];
        }
    }

    /**
     * @param array<string, mixed> $vector
     */
    #[DataProvider('vectors')]
    public function testAVectorReadsItsFile(array $vector): void
    {
        $cipher = Encryption::cipher($vector['envelope'], $this->projectKeys, ...self::place($vector));

        $this->assertSame($vector['content'], $cipher->decrypt((string) \base64_decode($vector['stored'], true), 0, true));
    }

    public static function rejects(): \Iterator
    {
        foreach (self::fixture()['rejects'] as $reject) {
            yield $reject['name'] => [$reject];
        }
    }

    /**
     * @param array<string, mixed> $reject
     */
    #[DataProvider('rejects')]
    public function testARejectDoesNotOpen(array $reject): void
    {
        try {
            Encryption::cipher($reject['envelope'], $this->projectKeys, ...self::place($reject));
            $this->fail('The file key opened');
        } catch (Exception $error) {
            $this->assertSame(Exception::GENERAL_SERVER_ERROR, $error->getType());
        }
    }

    /**
     * The project and file id a case is read at.
     *
     * @param array<string, mixed> $case
     * @return array{Document, string}
     */
    private static function place(array $case): array
    {
        return [
            new Document(['$id' => 'project' . $case['projectInternalId'], '$sequence' => $case['projectInternalId']]),
            $case['fileId'],
        ];
    }

    /**
     * @return array<string, mixed>
     */
    private static function fixture(): array
    {
        return \json_decode((string) \file_get_contents(self::FIXTURE), true, flags: JSON_THROW_ON_ERROR);
    }
}

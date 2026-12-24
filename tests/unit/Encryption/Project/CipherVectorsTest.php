<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Project;

use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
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
 * Cipher on its own, against the shared vectors, with the project keys stored
 * wrapped in a platform database.
 */
final class CipherVectorsTest extends TestCase
{
    private const string FIXTURE = __DIR__ . '/../../../resources/encryption/project-key-vectors.json';

    private const string VARIABLE = '_APP_OPENSSL_KEY_V3';

    private string|false $environment = false;

    private Database $dbForPlatform;

    private Cipher $cipher;

    protected function setUp(): void
    {
        $fixture = self::fixture();

        $this->environment = \getenv(self::VARIABLE);
        \putenv(self::VARIABLE . '=' . $fixture['masterKey']['value']);

        $this->dbForPlatform = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('cipher')
            ->setAuthorization(new Authorization());
        $this->dbForPlatform->create();

        // CE's own schema, not the merged Config an extending image adds to

        $schema = (include __DIR__ . '/../../../../app/config/collections.php')['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $schema['attributes'],
            indexes: $schema['indexes'],
        ));

        foreach ($fixture['projectKeys'] as $row) {
            $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projectKeys', new Document([
                '$id' => $row['projectInternalId'] . '-' . $row['version'],
                'projectInternalId' => $row['projectInternalId'],
                'projectId' => 'project' . $row['projectInternalId'],
                'version' => $row['version'],
                'wrappedKey' => $row['wrappedKey'],
                'wrapper' => $row['wrapper'],
                'wrapperVersion' => $row['wrapperVersion'],
                'algorithm' => Cipher::METHOD,
                'status' => Keys::STATUS_ACTIVE,
                'retiredAt' => null,
            ])));
        }

        $this->cipher = new Cipher(new Keys($this->dbForPlatform, new Env()));
    }

    protected function tearDown(): void
    {
        \putenv($this->environment === false ? self::VARIABLE : self::VARIABLE . '=' . $this->environment);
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
    public function testAVectorDecrypts(array $vector): void
    {
        $plaintext = $this->cipher->decrypt(\json_decode($vector['value'], true), $vector['projectInternalId'], $vector['collection'], $vector['attribute']);

        $this->assertSame($vector['plaintext'], $plaintext);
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
    public function testARejectIsAnError(array $reject): void
    {
        $value = \json_decode($reject['value'], true);

        $error = $this->decryptError($value, $reject['projectInternalId'], $reject['collection'], $reject['attribute']);

        // The error never carries the stored value
        $this->assertStringNotContainsString($value['data'], $error->getMessage());
    }

    public function testEncryptWritesTheFieldsOfTheFixtureFormat(): void
    {
        $fixture = \json_decode(self::fixture()['vectors'][0]['value'], true);

        $first = \json_decode($this->cipher->encrypt('same plaintext', '42', 'database_1_collection_2', 'secret', 1), true);
        $second = \json_decode($this->cipher->encrypt('same plaintext', '42', 'database_1_collection_2', 'secret', 1), true);

        $this->assertSame(['data', 'iv', 'tag', 'key'], \array_keys($fixture));
        $this->assertSame(\array_keys($fixture), \array_keys($first));
        $this->assertSame('42:1', $first['key']);
        $this->assertSame(24, \strlen($first['iv']));
        $this->assertSame(32, \strlen($first['tag']));
        $this->assertNotSame($first['iv'], $second['iv'], 'Every value gets its own IV');
        $this->assertNotSame($first['data'], $second['data']);
    }

    public function testAValueDecryptsWithTheKeyVersionItWasWrittenWith(): void
    {
        $first = $this->cipher->encrypt('written under version 1', '42', 'database_1_collection_2', 'secret', 1);
        $second = $this->cipher->encrypt('written under version 2', '42', 'database_1_collection_2', 'secret', 2);

        $this->assertSame('42:2', \json_decode($second, true)['key']);
        $this->assertSame('written under version 1', $this->cipher->decrypt(\json_decode($first, true), '42', 'database_1_collection_2', 'secret'));
        $this->assertSame('written under version 2', $this->cipher->decrypt(\json_decode($second, true), '42', 'database_1_collection_2', 'secret'));
    }

    /**
     * Sealed with no additional authenticated data: what a writer of this format produces, built here
     * with OpenSSL directly rather than through Cipher::encrypt.
     */
    public function testAValueSealedWithoutAdditionalDataDecryptsUnderItsProjectKey(): void
    {
        $key = \hex2bin(self::fixture()['projectKeys'][0]['key']);
        $iv = \random_bytes(12);
        $tag = '';
        $data = \openssl_encrypt('sealed without context', 'aes-256-gcm', $key, 0, $iv, $tag, '', 16);
        $value = ['data' => $data, 'iv' => \bin2hex($iv), 'tag' => \bin2hex($tag), 'key' => '42:1'];

        $this->assertSame('sealed without context', $this->cipher->decrypt($value, '42', 'database_1_collection_3', 'notes'));
    }

    public function testAValueNamingAnotherProjectsKeyIsAnError(): void
    {
        $value = \json_decode($this->cipher->encrypt('copied value', '42', 'database_1_collection_2', 'secret', 1), true);
        $this->assertSame('copied value', $this->cipher->decrypt($value, '42', 'database_1_collection_2', 'secret'));

        $error = $this->decryptError($value, '43', 'database_1_collection_2', 'secret');

        $this->assertStringContainsString('names project key 42:1, but is stored in project 43', $error->getMessage());
    }

    public function testAValueReadWithoutItsCollectionOrAttributeIsAnError(): void
    {
        $value = \json_decode($this->cipher->encrypt('value', '42', 'database_1_collection_2', 'secret', 1), true);

        $this->assertStringContainsString('collection and attribute', $this->decryptError($value, '42', '', 'secret')->getMessage());
        $this->assertStringContainsString('collection and attribute', $this->decryptError($value, '42', 'database_1_collection_2', '')->getMessage());
    }

    public function testEncryptRefusesAMissingProjectKey(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Project key 42-9 not found.');

        $this->cipher->encrypt('value', '42', 'database_1_collection_2', 'secret', 9);
    }

    public function testEncryptRefusesKeyVersionZero(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Project key version must be 1 or more.');

        $this->cipher->encrypt('value', '42', 'database_1_collection_2', 'secret', 0);
    }

    public function testAValueWhoseKeyIsForAnUnknownAlgorithmIsAnError(): void
    {
        $vector = \array_values(\array_filter(self::fixture()['vectors'], fn (array $vector) => $vector['name'] === 'secret of a user column'))[0];
        $value = \json_decode($vector['value'], true);

        $this->setKeyAlgorithm('42-1', 'chacha20-poly1305');
        $error = $this->decryptError($value, '42', $vector['collection'], $vector['attribute']);
        $this->assertStringContainsString('does not support', $error->getMessage());

        $this->setKeyAlgorithm('42-1', Keys::ALGORITHM);
        $this->assertSame($vector['plaintext'], $this->cipher->decrypt($value, '42', $vector['collection'], $vector['attribute']));
    }

    /**
     * @return array<string, mixed>
     */
    private static function fixture(): array
    {
        return \json_decode((string) \file_get_contents(self::FIXTURE), true, flags: JSON_THROW_ON_ERROR);
    }

    /**
     * The error decrypting throws. PHPUnit's own failures are RuntimeExceptions too, so the
     * decrypt is the only call inside the try.
     *
     * @param array<string, mixed> $value
     */
    private function decryptError(array $value, string $project, string $collection, string $attribute): \RuntimeException
    {
        try {
            $plaintext = $this->cipher->decrypt($value, $project, $collection, $attribute);
        } catch (\RuntimeException $error) {
            return $error;
        }

        $this->fail("A value decrypted in {$project} {$collection}.{$attribute}: " . \var_export($plaintext, true));
    }

    private function setKeyAlgorithm(string $id, string $algorithm): void
    {
        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projectKeys', $id, new Document(['algorithm' => $algorithm])));
        $this->dbForPlatform->purgeCachedDocument('projectKeys', $id);
    }
}

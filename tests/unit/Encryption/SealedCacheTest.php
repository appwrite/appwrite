<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Encryption\SealedCache;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory;
use Utopia\Cache\Cache;

final class SealedCacheTest extends TestCase
{
    private const string VALUE = '{"accessToken":"installation-token"}';

    /** Both APIs read this fixture: `platform/sealed_cache.rs` has the same test */
    private const string FIXTURE = __DIR__ . '/../../resources/encryption/sealed-cache.json';

    private Cache $shared;

    private Cache $sealed;

    /** @var array<string, string|false> */
    private array $env = [];

    protected function setUp(): void
    {
        $this->setKey('_APP_OPENSSL_KEY_CURRENT', '1');
        $this->setKey('_APP_OPENSSL_KEY_V1', 'sealed-cache-test-key');
        $this->shared = new Cache(new Memory());
        $this->sealed = SealedCache::of($this->shared);
    }

    protected function tearDown(): void
    {
        foreach ($this->env as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testAValueIsReadBackAndNeverStoredAsItIs(): void
    {
        $this->assertSame(self::VALUE, $this->sealed->save('7', self::VALUE, ttl: 60));

        $this->assertSame(self::VALUE, $this->sealed->load('7', 60));
        $this->assertStringNotContainsString('installation-token', (string) $this->shared->load('sealed:7', 60));
        // Entries written before values were encrypted are not read
        $this->shared->save('8', self::VALUE);
        $this->assertFalse($this->sealed->load('8', 60));
    }

    public function testAValueThatDoesNotDecryptIsAMiss(): void
    {
        foreach (['', 'text', '[]', self::VALUE, '{"data":"AA==","method":"aes-128-gcm","iv":"zz","tag":"zz","version":"1"}'] as $stored) {
            $this->shared->save('sealed:7', $stored);
            $this->assertFalse($this->sealed->load('7', 60), $stored);
        }

        $this->sealed->save('7', self::VALUE);
        $this->setKey('_APP_OPENSSL_KEY_V1', 'another-key');
        $this->assertFalse($this->sealed->load('7', 60));
    }

    public function testNothingIsCachedWithoutAKey(): void
    {
        $this->setKey('_APP_OPENSSL_KEY_V1', '');

        $this->assertFalse($this->sealed->save('7', self::VALUE));
        $this->assertFalse($this->shared->load('sealed:7', 60));
    }

    public function testTheEntryRustReadsIsRead(): void
    {
        $this->shared->save('sealed:7', \trim((string) \file_get_contents(self::FIXTURE)));

        $this->assertSame(self::VALUE, $this->sealed->load('7', 60));
    }

    private function setKey(string $name, string $value): void
    {
        $this->env[$name] ??= \getenv($name);
        \putenv($name . '=' . $value);
    }
}

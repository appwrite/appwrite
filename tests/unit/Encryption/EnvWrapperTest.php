<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Encryption\EnvWrapper;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class EnvWrapperTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_V3', '_APP_OPENSSL_KEY_V4'];

    private const string CONTEXT = 'appwrite/project-key/1|7|1';

    /**
     * @var array<string, string|false>
     */
    private array $environment = [];

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
            \putenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testUnwrapsWhatItWrapped(): void
    {
        $wrapper = new EnvWrapper();
        $key = \random_bytes(32);

        $wrapped = $wrapper->wrap($key, self::CONTEXT);

        $this->assertSame($key, $wrapper->unwrap($wrapped, '3', self::CONTEXT));
    }

    public function testWrappedKeyDoesNotHoldTheKey(): void
    {
        $wrapper = new EnvWrapper();
        $key = \random_bytes(32);

        $first = $wrapper->wrap($key, self::CONTEXT);
        $second = $wrapper->wrap($key, self::CONTEXT);

        $this->assertStringNotContainsString($key, (string) \base64_decode($first, true));
        $this->assertStringNotContainsString(\base64_encode($key), $first);
        $this->assertNotSame($first, $second, 'Every wrap uses a fresh IV');
    }

    public function testOtherMasterKeyDoesNotUnwrap(): void
    {
        $wrapper = new EnvWrapper();
        $wrapped = $wrapper->wrap(\random_bytes(32), self::CONTEXT);

        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Wrapped key does not open with master key version 3.');

        $wrapper->unwrap($wrapped, '3', self::CONTEXT);
    }

    public function testOtherContextDoesNotUnwrap(): void
    {
        $wrapper = new EnvWrapper();
        $wrapped = $wrapper->wrap(\random_bytes(32), self::CONTEXT);

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Wrapped key does not open with master key version 3.');

        $wrapper->unwrap($wrapped, '3', 'appwrite/project-key/1|8|1');
    }

    public function testNewMasterVersionStillUnwrapsKeysSealedUnderTheOldOne(): void
    {
        $key = \random_bytes(32);
        $wrapped = (new EnvWrapper('3'))->wrap($key, self::CONTEXT);

        \putenv('_APP_OPENSSL_KEY_V4=' . \base64_encode(\random_bytes(32)));
        $wrapper = new EnvWrapper('4');

        $this->assertSame('4', $wrapper->getVersion());
        $this->assertSame($key, $wrapper->unwrap($wrapped, '3', self::CONTEXT));
    }

    public function testResolveGeneratesAMasterKeyTheWrapperAccepts(): void
    {
        $master = EnvWrapper::resolve('');
        \putenv('_APP_OPENSSL_KEY_V3=' . $master);
        $wrapper = new EnvWrapper();
        $key = \random_bytes(32);

        $wrapper->verify();
        $this->assertSame($key, $wrapper->unwrap($wrapper->wrap($key, self::CONTEXT), '3', self::CONTEXT));
        $this->assertNotSame($master, EnvWrapper::resolve(''), 'Every install gets its own key');
    }

    public function testResolveKeepsAConfiguredMasterKey(): void
    {
        $master = \base64_encode(\random_bytes(32));

        $this->assertSame($master, EnvWrapper::resolve($master));
    }

    /**
     * @return \Iterator<string, array{0: string|null}>
     */
    public static function unusableMasterKeys(): \Iterator
    {
        yield 'missing' => [null];
        yield 'placeholder' => ['your-secret-key'];
        yield 'not base64' => [\str_repeat('!', 44)];
        yield 'too short' => [\base64_encode(\random_bytes(16))];
    }

    #[DataProvider('unusableMasterKeys')]
    public function testRefusesToWrapWithoutUsableMasterKey(?string $master): void
    {
        \putenv($master === null ? '_APP_OPENSSL_KEY_V3' : '_APP_OPENSSL_KEY_V3=' . $master);
        $wrapper = new EnvWrapper();

        try {
            $wrapper->verify();
            $this->fail('verify() accepted an unusable master key');
        } catch (\RuntimeException $error) {
            $this->assertSame('_APP_OPENSSL_KEY_V3 must be 32 random bytes in base64.', $error->getMessage());
        }

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('_APP_OPENSSL_KEY_V3 must be 32 random bytes in base64.');

        $wrapper->wrap(\random_bytes(32), self::CONTEXT);
    }
}

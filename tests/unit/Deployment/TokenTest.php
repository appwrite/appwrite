<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Token;
use PHPUnit\Framework\TestCase;

final class TokenTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_V1', '_APP_SIGNING_KEY_V1'];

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
        \putenv('_APP_OPENSSL_KEY_V1=unit-test-openssl-key');
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testSignsWithSigningKey(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=unit-test-signing-key');
        $token = Token::sign('deployment', Token::TYPE_SOURCE, 60);

        $this->assertTrue(Token::verify($token, 'deployment', Token::TYPE_SOURCE));

        \putenv('_APP_SIGNING_KEY_V1');
        $this->assertFalse(Token::verify($token, 'deployment', Token::TYPE_SOURCE), 'The encryption key alone must not verify a token made with the signing key');
    }

    public function testTokenSignedBeforeSigningKeyStillVerifies(): void
    {
        // Tokens made before the signing key were signed with the encryption key's value
        \putenv('_APP_SIGNING_KEY_V1=unit-test-openssl-key');
        $token = Token::sign('deployment', Token::TYPE_SOURCE, 60);

        \putenv('_APP_SIGNING_KEY_V1=unit-test-signing-key');

        $this->assertTrue(Token::verify($token, 'deployment', Token::TYPE_SOURCE));
        $this->assertFalse(Token::verify($token, 'another', Token::TYPE_SOURCE));
    }
}

<?php

declare(strict_types=1);

namespace Utopia\Auth\Tests\Proofs;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RequiresPhpExtension;
use PHPUnit\Framework\TestCase;
use Utopia\Auth\Hash;
use Utopia\Auth\Hashes\Argon2;
use Utopia\Auth\OAuth2\Prompts;
use Utopia\Auth\Proof;
use Utopia\Auth\Proofs\Code;
use Utopia\Auth\Proofs\Token;

#[RequiresPhpExtension('utopia')]
final class CodeTest extends TestCase
{
    private Code $code;

    protected function setUp(): void
    {
        $this->code = new Code(); // Using default length of 6
    }

    public function testProofUsesSelectedAuthImplementation(): void
    {
        $class = new \ReflectionClass(Proof::class);
        self::assertSame(new \ReflectionClass(Prompts::class)->isInternal(), $class->isInternal());
        self::assertTrue($class->isAbstract());
        self::assertTrue($class->getMethod('generate')->isAbstract());
        self::assertTrue($class->getProperty('hash')->isPromoted());
        $constructor = $class->getConstructor();
        self::assertNotNull($constructor);
        self::assertInstanceOf(Argon2::class, $constructor->getParameters()[0]->getDefaultValue());
        self::assertInstanceOf(Argon2::class, $this->code->getHash());
        self::assertNotSame($this->code->getHash(), new Code()->getHash());
    }

    public function testProofDispatchesToTheSuppliedHash(): void
    {
        $custom = new class () extends Hash {
            public function hash(string $value): string
            {
                return strrev($value);
            }

            public function verify(string $value, string $hash): bool
            {
                return $hash === $this->hash($value);
            }

            public function getName(): string
            {
                return 'test';
            }
        };
        $proof = new class ($custom) extends Proof {
            public function generate(): string
            {
                return "a\0b";
            }
        };
        self::assertSame($custom, $proof->getHash());
        self::assertSame("b\0a", $proof->hash($proof->generate()));
        self::assertTrue($proof->verify(proof: "a\0b", hash: "b\0a"));
        self::assertFalse($proof->verify('a', 'b'));
        self::assertSame($this->code, $this->code->setHash($custom));
        self::assertSame($custom, $this->code->getHash());
    }

    /** @return iterable<string, array{class-string<Code|Token>, int, string, string}> */
    public static function formats(): iterable
    {
        yield 'code' => [Code::class, 6, '/^[0-9]+$/D', 'Code length must be greater than 0'];
        yield 'token' => [Token::class, 256, '/^[0-9a-f]+$/D', 'Token length must be greater than 0'];
    }

    /** @param class-string<Code|Token> $class */
    #[DataProvider('formats')]
    public function testSelectedImplementationAndLengths(string $class, int $default, string $pattern, string $message): void
    {
        self::assertSame(
            new \ReflectionClass(Prompts::class)->isInternal(),
            new \ReflectionClass($class)->isInternal(),
        );
        $proof = new $class();
        self::assertSame($default, $proof->getLength());
        foreach ([1, 7, 129] as $length) {
            self::assertSame($proof, $proof->setLength(length: $length));
            $value = $proof->generate();
            self::assertSame($length, \strlen($value));
            self::assertMatchesRegularExpression($pattern, $value);
        }

        try {
            $proof->setLength(-1);
            self::fail('Expected invalid length');
        } catch (\Exception $exception) {
            self::assertSame($message, $exception->getMessage());
        }

        self::assertSame(129, $proof->getLength());
    }

    /** @param class-string<Code|Token> $class */
    #[DataProvider('formats')]
    public function testInvalidConstructorLength(string $class, int $default, string $pattern, string $message): void
    {
        $this->expectException(\Exception::class);
        $this->expectExceptionMessage($message);
        new $class(length: 0);
    }

    public function testGenerate(): void
    {
        $proof = $this->code->generate();

        $this->assertNotEmpty($proof);
        $this->assertSame(6, \strlen($proof)); // Default code length
        $this->assertMatchesRegularExpression('/^\d{6}$/', $proof);
    }

    public function testHash(): void
    {
        $proof = $this->code->generate();
        $hash = $this->code->hash($proof);

        $this->assertNotEmpty($hash);
    }

    public function testVerify(): void
    {
        $proof = $this->code->generate();
        $hash = $this->code->hash($proof);

        $this->assertTrue($this->code->verify($proof, $hash));
        $this->assertFalse($this->code->verify($proof . '0', $hash));
    }

    public function testCustomLength(): void
    {
        $code = new Code(8);
        $proof = $code->generate();

        $this->assertSame(8, \strlen($proof));
        $this->assertMatchesRegularExpression('/^\d{8}$/', $proof);
    }

    public function testGetLength(): void
    {
        $this->assertSame(6, $this->code->getLength());

        $code = new Code(8);
        $this->assertSame(8, $code->getLength());
    }

    public function testSetLength(): void
    {
        $this->code->setLength(4);
        $this->assertSame(4, $this->code->getLength());

        $proof = $this->code->generate();
        $this->assertSame(4, \strlen($proof));
        $this->assertMatchesRegularExpression('/^\d{4}$/', $proof);
    }

    public function testSetLengthInvalid(): void
    {
        $this->expectException(\Exception::class);
        $this->expectExceptionMessage('Code length must be greater than 0');
        $this->code->setLength(0);
    }
}

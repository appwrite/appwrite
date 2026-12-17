<?php

declare(strict_types=1);

namespace Utopia\Auth\Tests\OAuth2;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Depends;
use PHPUnit\Framework\Attributes\PreserveGlobalState;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use Utopia\Auth\Enums\AuthorizationDetail;
use Utopia\Auth\Enums\Claim;
use Utopia\Auth\Enums\Header;
use Utopia\Auth\Enums\Prompt;
use Utopia\Auth\OAuth2\InvalidClientMetadataException;
use Utopia\Auth\OAuth2\InvalidPromptException;
use Utopia\Auth\OAuth2\InvalidRequestUriException;
use Utopia\Auth\OAuth2\InvalidResourceException;
use Utopia\Auth\OAuth2\Prompts;

final class PromptsTest extends TestCase
{
    private static string|false $original;

    public static function setUpBeforeClass(): void
    {
        // The extension selects its classes when PHP starts. Give the isolated
        // process the opposite selection while preserving the other libraries.
        self::$original = getenv('_APP_EXTENSION_LIBRARIES');
        $libraries = array_diff(array_map(trim(...), explode(',', (string) self::$original)), ['', 'auth']);
        if (!new ReflectionClass(Prompts::class)->isInternal()) {
            $libraries[] = 'auth';
        }

        self::assertTrue(putenv('_APP_EXTENSION_LIBRARIES=' . implode(',', $libraries)));
    }

    public static function tearDownAfterClass(): void
    {
        putenv(self::$original === false ? '_APP_EXTENSION_LIBRARIES' : '_APP_EXTENSION_LIBRARIES=' . self::$original);
    }

    /** @return array{bool, array<mixed>} */
    #[RunInSeparateProcess]
    #[PreserveGlobalState(false)]
    public function testIsolatedPrompts(): array
    {
        return $this->snapshot();
    }

    /** @param array{bool, array<mixed>} $other */
    #[Depends('testIsolatedPrompts')]
    public function testPhpAndExtensionAgree(array $other): void
    {
        [$native, $results] = $this->snapshot();
        self::assertNotSame($native, $other[0], 'Expected one native and one PHP implementation');
        self::assertSame($results, $other[1]);
    }

    /** @return array{bool, array<mixed>} */
    private function snapshot(): array
    {
        $native = new ReflectionClass(Prompts::class)->isInternal();
        $results = [];
        foreach ([AuthorizationDetail::class, Claim::class, Header::class, Prompt::class] as $enum) {
            self::assertSame($native, new ReflectionClass($enum)->isInternal(), $enum);
            foreach ($enum::cases() as $case) {
                self::assertSame($case, $enum::from($case->value));
                $results[$enum][] = [$case->name, $case->value, serialize($case)];
            }

            self::assertNull($enum::tryFrom('unknown'));
        }

        foreach ([InvalidClientMetadataException::class, InvalidPromptException::class, InvalidRequestUriException::class, InvalidResourceException::class] as $class) {
            $reflection = new ReflectionClass($class);
            self::assertSame($native, $reflection->isInternal(), $class);
            $previous = new \RuntimeException('previous');
            $error = new $class('invalid value', 12, $previous);
            self::assertSame($previous, $error->getPrevious());
            $constant = $reflection->getReflectionConstant('ERROR_CODE');
            $results[$class] = [
                get_parent_class($error),
                $error->getMessage(),
                $error->getCode(),
                $constant === false ? null : $constant->getValue(),
                $constant === false ? null : (string) $constant->getType(),
            ];
        }

        foreach (['', 'login consent select_account consent', 'none', 'login unknown', 'none consent'] as $input) {
            try {
                $prompts = Prompts::fromString($input);
                $serialized = serialize($prompts);
                $restored = unserialize($serialized, ['allowed_classes' => [Prompts::class, Prompt::class]]);
                self::assertInstanceOf(Prompts::class, $restored);
                $copy = clone $restored;
                $results[] = [
                    $serialized,
                    $copy->toString(),
                    $prompts->toArray(),
                    $prompts->toString(),
                    $prompts->contains(Prompt::Login),
                ];
            } catch (InvalidPromptException $error) {
                $results[] = [$error::class, $error->getMessage()];
            }
        }

        return [$native, $results];
    }

    public function testParsesEmptyPrompt(): void
    {
        $prompts = Prompts::fromString('');

        $this->assertSame([], $prompts->toArray());
        $this->assertSame('', $prompts->toString());
        $this->assertFalse($prompts->contains(Prompt::Consent));
    }

    public function testParsesValidPromptValues(): void
    {
        $prompts = Prompts::fromString('login consent select_account consent');

        $values = $prompts->toArray();
        $this->assertSame('select_account', array_pop($values));
        $this->assertSame(['login', 'consent'], $values);
        $this->assertSame(['login', 'consent', 'select_account'], $prompts->toArray());
        $this->assertSame('login consent select_account', $prompts->toString());
        $this->assertTrue($prompts->contains(Prompt::Login));
        $this->assertTrue($prompts->contains(Prompt::Consent));
        $this->assertTrue($prompts->contains(Prompt::SelectAccount));
        $this->assertFalse($prompts->contains(Prompt::None));
    }

    /**
     * @param non-empty-string $prompt
     */
    #[DataProvider('invalidPromptProvider')]
    public function testRejectsInvalidPromptValues(string $prompt, string $message): void
    {
        $this->assertSame('invalid_request', InvalidPromptException::ERROR_CODE);

        $this->expectException(InvalidPromptException::class);
        $this->expectExceptionMessage($message);

        Prompts::fromString($prompt);
    }

    /**
     * @return \Iterator<string, array{prompt: non-empty-string, message: string}>
     */
    public static function invalidPromptProvider(): \Iterator
    {
        yield 'unknown value' => [
            'prompt' => 'login unknown',
            'message' => "Invalid prompt value 'unknown'.",
        ];
        yield 'none combined' => [
            'prompt' => 'none consent',
            'message' => 'prompt=none cannot be combined with other prompt values.',
        ];
    }
}

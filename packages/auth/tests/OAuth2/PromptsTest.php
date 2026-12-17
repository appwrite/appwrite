<?php

declare(strict_types=1);

namespace Utopia\Auth\Tests\OAuth2;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Depends;
use PHPUnit\Framework\Attributes\PreserveGlobalState;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use Utopia\Auth\Enums\AuthorizationDetail;
use Utopia\Auth\Enums\Claim;
use Utopia\Auth\Enums\Header;
use Utopia\Auth\Enums\Prompt;
use Utopia\Auth\OAuth2\AuthorizationDetails;
use Utopia\Auth\OAuth2\ClientIdentifierUrl;
use Utopia\Auth\OAuth2\ClientIdMetadataDocument;
use Utopia\Auth\OAuth2\InvalidClientMetadataException;
use Utopia\Auth\OAuth2\InvalidPromptException;
use Utopia\Auth\OAuth2\InvalidRequestUriException;
use Utopia\Auth\OAuth2\InvalidResourceException;
use Utopia\Auth\OAuth2\PAR;
use Utopia\Auth\OAuth2\Prompts;
use Utopia\Auth\OAuth2\RedirectUris;
use Utopia\Auth\OAuth2\ResourceIndicators;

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
        self::assertSame($native, new ReflectionClass(ClientIdMetadataDocument::class)->isInternal(), ClientIdMetadataDocument::class);
        $client = ClientIdentifierUrl::fromString('https://client.example/metadata');
        $extension = new \stdClass();
        $metadata = [
            'client_id' => $client->toString(),
            'token_endpoint_auth_method' => 'none',
            'redirect_uris' => ['https://client.example/cb', 'myapp:/callback'],
            'extension' => $extension,
            'nullable' => null,
        ];
        $document = ClientIdMetadataDocument::fromArray(clientId: $client, metadata: $metadata);
        self::assertSame($client, $document->clientId());
        self::assertSame($document->redirectUris(), $document->redirectUris());
        self::assertSame($extension, $document->get('extension'));
        self::assertSame($extension, $document->get('missing', $extension));
        self::assertNull($document->get('nullable', $extension));
        $recursive = ['marker' => $extension];
        $recursive['self'] = &$recursive;
        $withCycle = ClientIdMetadataDocument::fromArray($client, $metadata + ['cycle' => $recursive]);
        $cycle = $withCycle->get('cycle');
        self::assertIsArray($cycle);
        self::assertIsArray($cycle['self']);
        self::assertSame($extension, $cycle['self']['marker']);
        $metadata['nested'] = ['empty' => [], 'numbers' => [1, 0.25], 'enabled' => false, 'name' => "a\0b"];
        $decoded = ClientIdMetadataDocument::fromJson(clientId: $client, json: json_encode($metadata, JSON_THROW_ON_ERROR));
        $results[] = [
            serialize($document),
            $decoded->toArray(),
            $decoded->tokenEndpointAuthMethod(),
            $decoded->grantTypes(),
            $decoded->responseTypes(),
            $decoded->redirectUris()->toArray(),
        ];

        foreach ([AuthorizationDetail::class, Claim::class, Header::class, Prompt::class] as $enum) {
            $reflection = new ReflectionClass($enum);
            self::assertSame($native, $reflection->isInternal(), $enum);
            self::assertTrue($reflection->isFinal(), $enum);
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

        self::assertSame($native, new ReflectionClass(ClientIdentifierUrl::class)->isInternal(), ClientIdentifierUrl::class);
        foreach (['HTTPS://Client.example:8443/metadata?version=1', 'http://localhost/metadata', 'opaque-client-id'] as $value) {
            $results[] = ClientIdentifierUrl::isCandidate($value);
            foreach ([false, true] as $allowHttp) {
                try {
                    $identifier = ClientIdentifierUrl::fromString(value: $value, allowHttp: $allowHttp);
                    $serialized = serialize($identifier);
                    $restored = unserialize($serialized, ['allowed_classes' => [ClientIdentifierUrl::class]]);
                    self::assertInstanceOf(ClientIdentifierUrl::class, $restored);
                    $results[] = [$serialized, $restored->toString(), $restored->host()];
                } catch (InvalidClientMetadataException $error) {
                    $results[] = [$error::class, $error->getMessage()];
                }
            }
        }

        self::assertSame($native, new ReflectionClass(PAR::class)->isInternal(), PAR::class);
        foreach ([[Prompts::class, 'fromString'], [PAR::class, 'fromId'], [PAR::class, 'fromRequestUri']] as [$class, $method]) {
            $results[] = (string) new ReflectionMethod($class, $method)->getReturnType();
        }

        foreach (['grant123', "a\0b\xff"] as $id) {
            $par = PAR::fromId(prefix: 'urn:test:', id: $id);
            $parsed = PAR::fromRequestUri(prefix: 'urn:test:', requestUri: $par->requestUri());
            $serialized = serialize($parsed);
            $restored = unserialize($serialized, ['allowed_classes' => [PAR::class]]);
            self::assertInstanceOf(PAR::class, $restored);
            self::assertSame($id, $restored->id());
            $results[] = [$serialized, (clone $restored)->requestUri()];
        }

        self::assertSame($native, new ReflectionClass(RedirectUris::class)->isInternal(), RedirectUris::class);
        $callback = 'https://client.example/cb';
        $registered = RedirectUris::from([3 => $callback, '', 42, null, ['nested'], $callback, 'http://localhost:3118/callback']);
        $copy = $registered->toArray();
        array_pop($copy);
        $serialized = serialize($registered);
        $restored = unserialize($serialized, ['allowed_classes' => [RedirectUris::class]]);
        self::assertInstanceOf(RedirectUris::class, $restored);
        $results[] = [
            $serialized,
            $copy,
            $restored->toArray(),
            $restored->matches($callback),
            $restored->matches('http://localhost:54155/callback'),
            $restored->matches('http://localhost:54155/callback', allowLoopback: true),
            $restored->matches('http://localhost:54155/other', allowLoopback: true),
            RedirectUris::from([])->toArray(),
        ];

        self::assertSame($native, new ReflectionClass(AuthorizationDetails::class)->isInternal(), AuthorizationDetails::class);
        $details = new AuthorizationDetails([
            ['type' => 'project', 'identifiers' => ['p2', 42, 'p1'], 'actions' => ['read']],
            ['type' => 'organization', 'identifiers' => ['*']],
            ['type' => 'payment', 'actions' => ['initiate']],
        ]);
        $calls = [];
        $narrowed = $details->restrict('identifiers', static function (string $type, array $values) use (&$calls): ?array {
            $calls[] = [$type, $values];
            return match ($type) {
                'project' => ['p3', 'p1'],
                'organization' => ['o2', 'o1'],
                default => null,
            };
        }, '*');
        $results[] = [
            $calls,
            $details->toArray(),
            serialize($narrowed),
            $narrowed->grants('project', 'p1', 'identifiers'),
            $narrowed->grants('project', 'p3', 'identifiers'),
            $narrowed->grants('organization', 'o2', 'identifiers'),
        ];
        try {
            $details->restrict('actions', static fn (): never => throw new \RuntimeException('resolver failed'));
            self::fail('Expected the resolver exception');
        } catch (\RuntimeException $runtimeException) {
            self::assertSame('resolver failed', $runtimeException->getMessage());
        }

        self::assertSame($native, new ReflectionClass(ResourceIndicators::class)->isInternal(), ResourceIndicators::class);
        $api = 'https://api.example/';
        $files = 'https://files.example/';
        $granted = ResourceIndicators::from([$api, $files]);
        foreach ([[null, null], [null, $api], [$api, null], [[$files, $api, $files], $api], [[$api], $files], ['relative', null]] as [$value, $audience]) {
            try {
                $requested = ResourceIndicators::from(value: $value, audience: $audience);
                $serialized = serialize($requested);
                $restored = unserialize($serialized, ['allowed_classes' => [ResourceIndicators::class]]);
                self::assertInstanceOf(ResourceIndicators::class, $restored);
                $results[] = [
                    $serialized,
                    $restored->toArray(),
                    $restored->audience('default'),
                    $restored->isSubsetOf($granted),
                    $granted->isSubsetOf($restored),
                    $restored->equals($granted),
                ];
            } catch (InvalidResourceException $error) {
                $results[] = [$error::class, $error->getMessage()];
            }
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

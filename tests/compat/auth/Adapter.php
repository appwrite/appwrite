<?php

namespace Tests\Compat\Auth;

use Tests\Compat\Adapter as Base;
use Tests\Compat\Benchmarks;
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
use Utopia\Auth\Proofs\Code;
use Utopia\Auth\Proofs\Phrase;
use Utopia\Auth\Proofs\Token;
use Utopia\Auth\Store;

final class Adapter implements Base, Benchmarks
{
    public function operations(): array
    {
        return [
            'details.grants' => static fn (array $args) => new AuthorizationDetails($args['raw'])
                ->grants($args['type'], $args['value'], $args['field'], $args['wildcard']),
            'details.restrict' => static fn (array $args) => new AuthorizationDetails($args['raw'])
                ->restrict('identifiers', static fn (string $type, array $values): ?array => $args['allowed'][$type] ?? null, $args['wildcard'] ?? null)
                ->toArray(),
            'proof.words' => static function () {
                $properties = new \ReflectionClass(Phrase::class)->getDefaultProperties();
                return [$properties['adjectives'], $properties['nouns']];
            },
            'proof.generate' => static function (array $args) {
                $class = $args['format'] === 'code' ? Code::class : Token::class;
                $proof = isset($args['length']) ? new $class($args['length']) : new $class();
                if (isset($args['change'])) {
                    $proof->setLength($args['change']);
                }
                $value = $proof->generate();
                $pattern = $args['format'] === 'code' ? '/^[0-9]+$/D' : '/^[0-9a-f]+$/D';
                return [$proof->getLength(), \strlen($value), preg_match($pattern, $value) === 1];
            },
            'store.merge' => static function (array $args) {
                $store = new Store()->setKey($args['key']);
                foreach ($args['properties'] as [$name, $value]) {
                    $store->setProperty($name, $value);
                }
                $store->decode($args['data']);
                return [$store->encode(), $store->getKey(), $store->getProperty($args['lookup'], 'missing')];
            },
            'metadata.parse' => static function (array $args) {
                $id = ClientIdentifierUrl::fromString($args['clientId']);
                $doc = isset($args['json'])
                    ? ClientIdMetadataDocument::fromJson($id, $args['json'])
                    : ClientIdMetadataDocument::fromArray($id, $args['metadata']);
                return [
                    $doc->clientId()->toString(),
                    $doc->tokenEndpointAuthMethod(),
                    $doc->grantTypes(),
                    $doc->responseTypes(),
                    $doc->redirectUris()->toArray(),
                    $doc->get('extension', 'fallback'),
                    $doc->toArray(),
                ];
            },
            'client.candidate' => static fn (array $args) => ClientIdentifierUrl::isCandidate($args['value']),
            'client.parse' => static function (array $args) {
                $id = ClientIdentifierUrl::fromString($args['value'], $args['allowHttp'] ?? false);
                return [$id->toString(), $id->host()];
            },
            'enums.values' => static fn (array $args) => [
                'AuthorizationDetail' => array_column(AuthorizationDetail::cases(), 'value'),
                'Claim' => array_column(Claim::cases(), 'value'),
                'Header' => array_column(Header::cases(), 'value'),
            ],
            'oauth2.errors' => static fn (array $args) => array_map(
                static fn (string $class) => [$class, defined($class . '::ERROR_CODE') ? constant($class . '::ERROR_CODE') : null],
                [InvalidClientMetadataException::class, InvalidPromptException::class, InvalidRequestUriException::class, InvalidResourceException::class],
            ),
            'par.from_id' => static function (array $args) {
                $par = PAR::fromId($args['prefix'], $args['id']);
                return [$par->id(), $par->requestUri()];
            },
            'par.from_request_uri' => static function (array $args) {
                $par = PAR::fromRequestUri($args['prefix'], $args['requestUri']);
                return [$par->id(), $par->requestUri()];
            },
            'resources.parse' => static function (array $args) {
                $requested = ResourceIndicators::from($args['resources'], $args['audience'] ?? null);
                $granted = ResourceIndicators::from(['https://api.example/', 'https://files.example/']);
                return [
                    $requested->toArray(),
                    $requested->audience('default'),
                    $requested->isSubsetOf($granted),
                    $requested->equals($granted),
                ];
            },
            'redirect.match' => static function (array $args) {
                $uris = RedirectUris::from($args['registered']);
                return [$uris->toArray(), $uris->matches($args['presented'], $args['allowLoopback'] ?? false)];
            },
            'prompt.try_from' => static fn (array $args) => Prompt::tryFrom($args['prompt'])?->value,
            'prompts.parse' => static function (array $args) {
                $prompts = Prompts::fromString($args['prompt']);
                return ['array' => $prompts->toArray(), 'string' => $prompts->toString()];
            },
            'prompts.contains' => static function (array $args) {
                $prompts = Prompts::fromString($args['prompt']);
                return $prompts->contains(Prompt::from($args['requested']));
            },
        ];
    }

    public function benchmarks(): array
    {
        return [
            'client.parse' => ['Parse a client identifier URL and read its value and host', static function () {
                $input = 'https://client.example:8443/metadata?version=1';
                $id = ClientIdentifierUrl::fromString($input);
                if ($id->host() !== 'client.example' || $id->toString() !== $input) {
                    throw new \LogicException('Unexpected client identifier URL');
                }
                return static function () use ($input) {
                    $id = ClientIdentifierUrl::fromString($input);
                    return [$id->toString(), $id->host()];
                };
            }],
            'details.grants' => ['Check an action on a typed authorization entry', static function () {
                $details = new AuthorizationDetails([['type' => 'files', 'actions' => ['read', 'write']]]);
                if (!$details->grants('files', 'write', 'actions')) {
                    throw new \LogicException('Unexpected grant result');
                }
                return static fn () => $details->grants('files', 'write', 'actions');
            }],
            'enums.lookup' => [
                'Look up a claim, a header and an authorization detail',
                static fn () => static fn () => [Claim::tryFrom('client_id'), Header::tryFrom('kid'), AuthorizationDetail::tryFrom('actions')],
            ],
            'proof.code' => ['Generate a six-digit proof', static function () {
                $proof = new Code();
                return static fn () => $proof->generate();
            }],
            'proof.token' => ['Generate a 32-character hexadecimal proof', static function () {
                $proof = new Token(32);
                return static fn () => $proof->generate();
            }],
            'store.merge' => ['Decode and encode a store with three properties', static function () {
                $encoded = base64_encode('{"name":"example","active":true,"scores":[1,2,3]}');
                if (new Store()->decode($encoded)->encode() !== $encoded) {
                    throw new \LogicException('Unexpected store round trip');
                }
                return static fn () => new Store()->decode($encoded)->encode();
            }],
            'metadata.parse' => ['Parse a client metadata document with two redirect URIs', static function () {
                $id = ClientIdentifierUrl::fromString('https://client.example/metadata');
                $json = '{"client_id":"https://client.example/metadata","token_endpoint_auth_method":"none","redirect_uris":["https://client.example/cb","myapp:/callback"]}';
                $doc = ClientIdMetadataDocument::fromJson($id, $json);
                if ($doc->redirectUris()->toArray() !== ['https://client.example/cb', 'myapp:/callback']) {
                    throw new \LogicException('Unexpected client redirect URIs');
                }
                return static fn () => ClientIdMetadataDocument::fromJson($id, $json)->redirectUris()->toArray();
            }],
            'par.parse' => ['Parse and serialize a pushed authorization request URI', static function () {
                $prefix = 'urn:appwrite:oauth2:request:';
                $uri = 'urn:appwrite:oauth2:request:grant123';
                $parsed = PAR::fromRequestUri($prefix, $uri);
                if ($parsed->id() !== 'grant123' || $parsed->requestUri() !== $uri) {
                    throw new \LogicException('Unexpected PAR parse result');
                }
                return static function () use ($prefix, $uri) {
                    $parsed = PAR::fromRequestUri($prefix, $uri);
                    return [$parsed->id(), $parsed->requestUri()];
                };
            }],
            'resources.parse' => ['Normalize three resources with one duplicate and a matching audience', static function () {
                $values = ['https://api.example/', 'https://files.example/', 'https://api.example/'];
                $audience = $values[0];
                $parsed = ResourceIndicators::from($values, $audience);
                if ($parsed->toArray() !== [$audience, $values[1]]) {
                    throw new \LogicException('Unexpected resource normalization');
                }
                return static fn () => ResourceIndicators::from($values, $audience)->toArray();
            }],
            'redirect.match' => ['Match a registered loopback URI with an ephemeral port', static function () {
                $uris = RedirectUris::from(['https://client.example/cb', 'http://localhost:3118/callback']);
                $presented = 'http://localhost:54155/callback';
                if (!$uris->matches($presented, true) || $uris->matches($presented)) {
                    throw new \LogicException('Unexpected redirect match');
                }
                return static fn () => $uris->matches($presented, true);
            }],
            'prompts.parse' => ['Parse and serialize a repeated OIDC prompt list', static function () {
                $input = 'login consent select_account consent';
                $parsed = Prompts::fromString($input);
                if ($parsed->toArray() !== ['login', 'consent', 'select_account']) {
                    throw new \LogicException('Unexpected prompt parse result');
                }
                return static function () use ($input) {
                    $parsed = Prompts::fromString($input);
                    return [$parsed->toArray(), $parsed->toString()];
                };
            }],
        ];
    }
}

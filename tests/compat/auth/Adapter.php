<?php

namespace Tests\Compat\Auth;

use Tests\Compat\Adapter as Base;
use Tests\Compat\Benchmarks;
use Utopia\Auth\Enums\AuthorizationDetail;
use Utopia\Auth\Enums\Claim;
use Utopia\Auth\Enums\Header;
use Utopia\Auth\Enums\Prompt;
use Utopia\Auth\OAuth2\InvalidClientMetadataException;
use Utopia\Auth\OAuth2\InvalidPromptException;
use Utopia\Auth\OAuth2\InvalidRequestUriException;
use Utopia\Auth\OAuth2\InvalidResourceException;
use Utopia\Auth\OAuth2\PAR;
use Utopia\Auth\OAuth2\Prompts;

final class Adapter implements Base, Benchmarks
{
    public function operations(): array
    {
        return [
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
            'enums.lookup' => [
                'Look up a claim, a header and an authorization detail',
                static fn () => static fn () => [Claim::tryFrom('client_id'), Header::tryFrom('kid'), AuthorizationDetail::tryFrom('actions')],
            ],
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

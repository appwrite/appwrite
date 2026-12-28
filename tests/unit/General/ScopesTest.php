<?php

declare(strict_types=1);

namespace Tests\Unit\General;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Scopes are a public contract: they are stored on API keys, functions and
 * sites, and OAuth2 clients such as MCP hosts save the list they registered
 * with and keep requesting it. `app/config/scopes/lock.json` records every
 * scope that has shipped, so a removal fails here instead of in production.
 */
final class ScopesTest extends TestCase
{
    private const string SCOPES = __DIR__ . '/../../../app/config/scopes';

    /**
     * Reads each catalog from its file rather than the registry: Cloud runs this
     * suite with its own, larger catalogs registered, and locks those itself.
     *
     * @return \Iterator<string, array{string}>
     */
    public static function catalogs(): \Iterator
    {
        yield 'project' => ['project'];
        yield 'organization' => ['organization'];
        yield 'account' => ['account'];
    }

    #[DataProvider('catalogs')]
    public function testLockedScopesAreNotRemoved(string $catalog): void
    {
        $scopes = $this->scopes($catalog);

        foreach ($this->locked($catalog) as $scope) {
            $this->assertArrayHasKey(
                $scope,
                $scopes,
                "Scope '{$scope}' was removed from the {$catalog} scopes. Clients that stored it would be rejected; keep it and mark it 'deprecated' => true instead."
            );
        }
    }

    #[DataProvider('catalogs')]
    public function testScopesAreLocked(string $catalog): void
    {
        $locked = $this->locked($catalog);

        foreach (\array_keys($this->scopes($catalog)) as $scope) {
            $this->assertContains(
                $scope,
                $locked,
                "Scope '{$scope}' is not in app/config/scopes/lock.json. Add it under '{$catalog}'; once shipped it cannot be removed."
            );
        }
    }

    /**
     * @return array<string, array<string, mixed>>
     */
    private function scopes(string $catalog): array
    {
        return \json_decode((string) \file_get_contents(self::SCOPES . '/' . $catalog . '.json'), true, flags: JSON_THROW_ON_ERROR);
    }

    /**
     * @return array<string>
     */
    private function locked(string $catalog): array
    {
        $lock = \json_decode((string) \file_get_contents(self::SCOPES . '/lock.json'), true, flags: JSON_THROW_ON_ERROR);

        return $lock[$catalog] ?? [];
    }
}

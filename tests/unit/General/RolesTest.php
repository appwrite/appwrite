<?php

declare(strict_types=1);

namespace Tests\Unit\General;

use Appwrite\Utopia\Database\Documents\User;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class RolesTest extends TestCase
{
    public static function consoleRoles(): \Iterator
    {
        yield 'admin' => [User::ROLE_ADMIN];
        yield 'developer' => [User::ROLE_DEVELOPER];
        yield 'owner' => [User::ROLE_OWNER];
    }

    #[DataProvider('consoleRoles')]
    public function testConsoleRolesCanAccessPublicEndpoints(string $role): void
    {
        $roles = include __DIR__ . '/../../../app/config/roles.php';

        $this->assertContains('public', $roles[$role]['scopes']);
    }
}

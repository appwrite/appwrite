<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Database\Validator;

use Appwrite\Utopia\Database\Validator\RoleId;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Http\Http;

final class RoleIdTest extends TestCase
{
    public function testAnIdARoleLeavesOutIsRefused(): void
    {
        $validator = new RoleId();

        foreach (['0', '', '_x', 0, null] as $refused) {
            $this->assertFalse($validator->isValid($refused), \var_export($refused, true));
        }
        foreach (['00', '0a', '1', 'user1', 'unique()'] as $accepted) {
            $this->assertTrue($validator->isValid($accepted), $accepted);
        }
    }

    public function testEveryRouteThatCreatesAUserRefusesTheIdZero(): void
    {
        require_once __DIR__ . '/../../../../../app/controllers/general.php';

        $database = $this->createStub(Database::class);
        $database->method('getMaxUidLength')->willReturn(36);

        $paths = ['/v1/account', '/v1/account/tokens/email', '/v1/account/tokens/magic-url', '/v1/account/tokens/phone'];
        $checked = [];
        foreach (Http::getRoutes()['POST'] as $route) {
            if (! \in_array($route->getPath(), $paths, true)) {
                continue;
            }
            $validator = $route->getParams()['userId']['validator']($database);
            $this->assertFalse($validator->isValid('0'), $route->getPath());
            foreach (['00', '0a', 'unique()'] as $accepted) {
                $this->assertTrue($validator->isValid($accepted), "{$route->getPath()} {$accepted}");
            }
            $checked[$route->getPath()] = true;
        }

        $this->assertEqualsCanonicalizing($paths, \array_keys($checked));
    }
}

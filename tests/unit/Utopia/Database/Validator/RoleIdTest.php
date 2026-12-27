<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Database\Validator;

use Appwrite\Utopia\Database\Validator\RoleId;
use PHPUnit\Framework\TestCase;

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
}

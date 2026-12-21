<?php

declare(strict_types=1);

namespace Tests\Unit\General;

use PHPUnit\Framework\TestCase;

/**
 * Starting the server creates no keys: the console and every project get theirs from the V25 migration or
 * with the project. CI migrates its stack, so e2e cannot see a key the server made at boot.
 */
final class BootTest extends TestCase
{
    private const string HTTP = __DIR__ . '/../../../app/http.php';

    public function testServerSetupCreatesNoProjectKeys(): void
    {
        $source = \file_get_contents(self::HTTP);

        $this->assertIsString($source);
        $this->assertStringNotContainsString('Appwrite\\Encryption\\Project\\Keys', $source);
        $this->assertStringNotContainsString('projectKeys', $source);
    }
}

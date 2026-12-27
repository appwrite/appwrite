<?php

declare(strict_types=1);

namespace Tests\Unit\Functions;

use Appwrite\Functions\Runtimes;
use PHPUnit\Framework\TestCase;

final class RuntimesTest extends TestCase
{
    private const array CATALOG = [
        'node-16.0' => ['key' => 'node'],
        'node-22' => ['key' => 'node'],
        'node-24' => ['key' => 'node'],
        'bun-1.3' => ['key' => 'bun'],
        'flutter-3.35' => ['key' => 'flutter'],
        'flutter-3.44' => ['key' => 'flutter'],
    ];

    public function testAllowList(): void
    {
        $this->assertSame([], Runtimes::allowList(''));
        $this->assertSame(['static-1', 'node-24'], Runtimes::allowList(' static-1, node-24 ,'));
    }

    public function testLatestIsTheNewestEnabledVersion(): void
    {
        $this->assertSame('node-24', Runtimes::latest('node', self::CATALOG, []));
        $this->assertSame('node-22', Runtimes::latest('node', self::CATALOG, ['node-16.0', 'node-22', 'bun-1.3']));
        $this->assertNull(Runtimes::latest('node', self::CATALOG, ['bun-1.3']));
    }

    public function testResolveKeepsAnEnabledDefault(): void
    {
        $this->assertSame('node-24', Runtimes::resolve('node-24', self::CATALOG, []));
        $this->assertSame('node-24', Runtimes::resolve('node-24', self::CATALOG, ['node-24']));
    }

    public function testResolveFallsBackToTheNewestEnabledVersionOfTheSameRuntime(): void
    {
        $this->assertSame('node-22', Runtimes::resolve('node-24', self::CATALOG, ['node-16.0', 'node-22', 'bun-1.3']));
        $this->assertSame('flutter-3.35', Runtimes::resolve('flutter-3.44', self::CATALOG, ['static-1', 'node-22', 'flutter-3.35']));
        $this->assertNull(Runtimes::resolve('node-24', self::CATALOG, ['bun-1.3']));
        $this->assertNull(Runtimes::resolve('node-99', self::CATALOG, ['node-22']));
    }
}

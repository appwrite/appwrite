<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Platform;
use PHPUnit\Framework\TestCase;

final class PlatformTest extends TestCase
{
    public function testWebHostnamesAreTrusted(): void
    {
        $hostnames = Platform::getHostnames([
            ['type' => Platform::TYPE_WEB, 'hostname' => 'App.Example.com'],
            ['type' => 'flutter-web', 'hostname' => 'flutter.example.com'],
            ['type' => Platform::TYPE_WEB, 'hostname' => ''],
        ]);

        $this->assertSame(['app.example.com', 'flutter.example.com'], \array_values($hostnames));
    }

    public function testNativeAppIdsAreNotHostnames(): void
    {
        // Read as a DNS name, an app ID is a public domain anyone may register.
        $hostnames = Platform::getHostnames([
            ['type' => Platform::TYPE_ANDROID, 'key' => 'com.acme.app'],
            ['type' => 'flutter-ios', 'key' => 'com.acme.ios'],
            ['type' => Platform::TYPE_WINDOWS, 'key' => 'acme.windows'],
            ['type' => Platform::TYPE_LINUX, 'key' => 'acme.linux'],
        ]);

        $this->assertSame([], $hostnames);
    }

    public function testNativeAppsKeepTheirSchemes(): void
    {
        $schemes = Platform::getSchemes([
            ['type' => Platform::TYPE_ANDROID, 'key' => 'com.acme.app'],
        ]);

        $this->assertSame([Platform::SCHEME_ANDROID], \array_values($schemes));
    }

    public function testLoopbackHostnames(): void
    {
        foreach (['localhost', 'LocalHost', 'app.localhost', '127.0.0.1', '[::1]'] as $hostname) {
            $this->assertTrue(Platform::isLoopback($hostname), $hostname);
        }

        foreach (['', 'example.com', 'xlocalhost', 'localhost.example.com', '127.0.0.1.example.com', '[::1].evil.com', '127.0.0.2'] as $hostname) {
            $this->assertFalse(Platform::isLoopback($hostname), $hostname);
        }
    }

    public function testConsoleOnPublicDomainDropsLoopback(): void
    {
        $hostnames = Platform::getConsoleHostnames(
            ['appwrite.io', 'localhost', 'cloud.appwrite.io', '127.0.0.1', 'dev.localhost'],
            ['cloud.appwrite.io', 'cloud.appwrite.io'],
        );

        $this->assertSame(['appwrite.io', 'cloud.appwrite.io'], $hostnames);
    }

    public function testConsoleOnLoopbackKeepsLoopback(): void
    {
        $hostnames = ['appwrite.test', 'localhost'];

        $this->assertSame($hostnames, Platform::getConsoleHostnames($hostnames, ['localhost', 'appwrite.test']));
        $this->assertSame($hostnames, Platform::getConsoleHostnames($hostnames, ['', 'localhost']));
    }

    public function testConsoleWithoutKnownHostDropsLoopback(): void
    {
        $this->assertSame(['example.com'], Platform::getConsoleHostnames(['localhost', 'example.com'], ['', '']));
    }
}

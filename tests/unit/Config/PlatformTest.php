<?php

declare(strict_types=1);

namespace Tests\Unit\Config;

use Appwrite\Network\Https;
use Appwrite\Network\InternalHosts;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Network\Environment;

final class PlatformTest extends TestCase
{
    use Environment;

    private const string CONFIG = __DIR__ . '/../../../app/config/platform.php';
    private const string DOMAIN = 'appwrite.example.com';
    private const string CONSOLE_DOMAIN = 'console.example.com';

    /**
     * @return array<string, array{?string, string}>
     */
    public static function forceCases(): array
    {
        return [
            'unset' => [null, 'http://' . self::CONSOLE_DOMAIN],
            'empty' => ['', 'http://' . self::CONSOLE_DOMAIN],
            'legacy true' => ['true', 'http://' . self::CONSOLE_DOMAIN],
            'disabled' => [Https::DISABLED, 'http://' . self::CONSOLE_DOMAIN],
            'enabled' => [Https::ENABLED, 'https://' . self::CONSOLE_DOMAIN],
        ];
    }

    #[DataProvider('forceCases')]
    public function testConsoleUrlFollowsForcedHttps(?string $force, string $expected): void
    {
        $platform = $this->load([
            Https::VARIABLE_FORCE => $force,
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
            InternalHosts::VARIABLE_CONSOLE_DOMAIN => self::CONSOLE_DOMAIN,
        ]);

        $this->assertSame($expected, $platform['consoleUrl'], 'Only "enabled" may build an https console URL');
    }

    /**
     * @return array<string, array{?string, string, string}>
     */
    public static function overrideCases(): array
    {
        return [
            'https while forced https is off' => [null, 'https://console.internal/', 'https://console.internal'],
            'http while forced https is on' => [Https::ENABLED, 'http://console.internal:8080/', 'http://console.internal:8080'],
        ];
    }

    #[DataProvider('overrideCases')]
    public function testConsoleUrlOverridesForcedHttps(?string $force, string $consoleUrl, string $expected): void
    {
        $platform = $this->load([
            Https::VARIABLE_FORCE => $force,
            self::VARIABLE_CONSOLE_URL => $consoleUrl,
            InternalHosts::VARIABLE_DOMAIN => self::DOMAIN,
            InternalHosts::VARIABLE_CONSOLE_DOMAIN => self::CONSOLE_DOMAIN,
        ]);

        $this->assertSame($expected, $platform['consoleUrl'], '_APP_CONSOLE_URL must win over the derived console URL');
    }

    /**
     * @param array<string, ?string> $variables a null value, or a variable of VARIABLES left out, is unset
     * @return array<string, mixed>
     */
    private function load(array $variables): array
    {
        $platform = $this->withEnvironment($variables, fn (): mixed => include self::CONFIG);

        $this->assertIsArray($platform);

        return $platform;
    }
}

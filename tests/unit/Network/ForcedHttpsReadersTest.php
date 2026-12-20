<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Https;
use PHPUnit\Framework\TestCase;

final class ForcedHttpsReadersTest extends TestCase
{
    private const string ROOT = __DIR__ . '/../../..';
    private const array DIRECTORIES = ['src', 'app'];
    private const array ALLOWED = ['src/Appwrite/Network/Https.php'];

    public function testOnlyHttpsNamesTheForcedHttpsVariable(): void
    {
        $literal = "'" . Https::VARIABLE_FORCE . "'";
        $offenders = [];

        foreach (self::DIRECTORIES as $directory) {
            $files = new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator(self::ROOT . '/' . $directory, \FilesystemIterator::SKIP_DOTS));

            foreach ($files as $file) {
                if (!$file instanceof \SplFileInfo || !$file->isFile()) {
                    continue;
                }

                $path = \substr($file->getPathname(), \strlen(self::ROOT) + 1);
                if (\in_array($path, self::ALLOWED, true)) {
                    continue;
                }

                $content = \file_get_contents($file->getPathname());
                if ($content !== false && \str_contains($content, $literal)) {
                    $offenders[] = $path;
                }
            }
        }

        \sort($offenders);

        $this->assertSame([], $offenders, 'Read forced HTTPS through ' . Https::class . ' (enabled(), scheme(), forces() or VARIABLE_FORCE), not the raw ' . $literal . ' literal.');
    }

    public function testTheAllowedReadersStillNameTheVariable(): void
    {
        foreach (self::ALLOWED as $path) {
            $content = \file_get_contents(self::ROOT . '/' . $path);

            $this->assertIsString($content, $path . ' exists');
            $this->assertStringContainsString("'" . Https::VARIABLE_FORCE . "'", $content, $path . ' is allowed because it defines the variable name');
        }
    }
}

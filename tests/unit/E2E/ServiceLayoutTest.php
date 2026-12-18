<?php

declare(strict_types=1);

namespace Tests\Unit\E2E;

use PHPUnit\Framework\TestCase;

/**
 * A service's end-to-end tests live in one `<Name>Base.php` trait of per-endpoint methods and in
 * `<Name>{Console,Custom}{Client,Server}Test.php` classes that use it, so the same endpoint test runs on
 * every backend and platform. A feature- or backend-specific test file does not belong there.
 *
 * ServiceLayoutExceptions.txt lists the files that predate the rule. It only shrinks: a listed file that
 * is gone or that now follows the layout fails here until its line is removed.
 */
final class ServiceLayoutTest extends TestCase
{
    private const SUFFIXES = [
        'Base.php',
        'ConsoleClientTest.php',
        'ConsoleServerTest.php',
        'CustomClientTest.php',
        'CustomServerTest.php',
    ];

    public function testNewFilesFollowTheServiceLayout(): void
    {
        $unlisted = \array_values(\array_diff(\array_filter($this->files(), $this->breaksLayout(...)), $this->exceptions()));

        $this->assertSame(
            [],
            $unlisted,
            "Files under tests/e2e/Services must be <Name>Base.php or <Name>{Console,Custom}{Client,Server}Test.php. "
            . "Put the test in the service's per-endpoint trait instead of a new file:\n" . \implode("\n", $unlisted)
        );
    }

    public function testExceptionsOnlyShrink(): void
    {
        $files = $this->files();
        $stale = [];
        foreach ($this->exceptions() as $path) {
            if (!\in_array($path, $files, true)) {
                $stale[] = "{$path} no longer exists";
            } elseif (!$this->breaksLayout($path)) {
                $stale[] = "{$path} follows the layout";
            }
        }

        $this->assertSame([], $stale, "Remove these lines from ServiceLayoutExceptions.txt:\n" . \implode("\n", $stale));
    }

    private function breaksLayout(string $path): bool
    {
        $name = \basename($path);
        foreach (self::SUFFIXES as $suffix) {
            if (\str_ends_with($name, $suffix)) {
                $prefix = \substr($name, 0, -\strlen($suffix));

                return $prefix === '' || !\ctype_upper($prefix[0]) || !\ctype_alnum($prefix);
            }
        }

        return true;
    }

    /**
     * Every file under tests/e2e/Services, relative to the repository root.
     *
     * @return list<string>
     */
    private function files(): array
    {
        $root = \dirname(__DIR__, 3);
        $found = [];
        $iterator = new \RecursiveIteratorIterator(
            new \RecursiveDirectoryIterator($root . '/tests/e2e/Services', \FilesystemIterator::SKIP_DOTS)
        );
        foreach ($iterator as $file) {
            if ($file->isFile()) {
                $found[] = \substr($file->getPathname(), \strlen($root) + 1);
            }
        }
        \sort($found);

        return $found;
    }

    /**
     * @return list<string>
     */
    private function exceptions(): array
    {
        $lines = \file(__DIR__ . '/ServiceLayoutExceptions.txt', FILE_IGNORE_NEW_LINES | FILE_SKIP_EMPTY_LINES);
        $this->assertIsArray($lines);

        return $lines;
    }
}

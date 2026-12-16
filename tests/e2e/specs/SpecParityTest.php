<?php

declare(strict_types=1);

namespace Tests\E2E\Specs;

use Appwrite\Platform\Tasks\Specs;
use Appwrite\Runtimes\Runtimes;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;

final class SpecParityTest extends TestCase
{
    public static function modes(): \Generator
    {
        yield 'normal' => ['normal', 'disabled'];
        yield 'preview' => ['normal', 'enabled'];
        yield 'mocks' => ['mocks', 'disabled'];
    }

    #[DataProvider('modes')]
    #[RunInSeparateProcess]
    public function testSpecBytes(string $mode, string $preview): void
    {
        $root = \dirname(__DIR__, 3);
        $directory = $root . '/app/config/specs';
        $this->assertSame([], \glob("$directory/*"), 'Requires a disposable container with an empty specs directory');
        \putenv("_APP_SDK_PREVIEW=$preview");
        Config::setParam('runtimes', (new Runtimes('v5'))->getAll(supported: false));
        require $root . '/app/controllers/general.php';
        (new Specs())->action('latest', $mode, 'no', null, null);
        $reference = $this->collect($directory);
        $version = $mode === 'mocks' ? 'mocks' : 'latest';
        foreach (['', '-client', '-server', '-console'] as $suffix) {
            $this->assertArrayHasKey("open-api3-$version$suffix.json", $reference);
        }

        $process = \proc_open([PHP_BINARY, 'app/cli.php', 'specs', '--version=latest', "--mode=$mode", '--git=no'], [], $pipes, $root);
        $this->assertIsResource($process);
        $this->assertSame(0, \proc_close($process));
        $this->assertSame($reference, $this->collect($directory));
    }

    /** @return array<string, string> */
    private function collect(string $directory): array
    {
        $files = [];
        foreach (\glob("$directory/*") as $file) {
            $this->assertGreaterThan(0, \filesize($file));
            $files[\basename($file)] = \hash_file('sha256', $file);
            \unlink($file);
        }

        return $files;
    }
}

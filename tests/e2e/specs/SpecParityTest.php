<?php

declare(strict_types=1);

namespace Tests\E2E\Specs;

use Appwrite\Platform\Modules\Teams\Services\Http as TeamsService;
use Appwrite\Platform\Tasks\Specs;
use Appwrite\Runtimes\Runtimes;
use Appwrite\SDK\Specification\SpecPlatform;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Platform\Service;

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
        $this->assertSame([], $this->outputs($directory), 'Requires a disposable container with an empty specs directory');
        $version = $preview === 'enabled' ? 'preview' : 'latest';
        \putenv("_APP_SDK_PREVIEW=$preview");
        Config::setParam('runtimes', (new Runtimes('v5'))->getAll(supported: false));
        require $root . '/app/controllers/general.php';
        (new Specs())->action($version, $mode, 'no', null, null);
        $reference = $this->collect($directory, 'php');
        $prefix = $mode === 'mocks' ? 'mocks' : $version;
        $this->assertCount(4, $reference);
        foreach (['', '-client', '-server', '-console'] as $suffix) {
            $this->assertArrayHasKey("open-api3-$prefix$suffix.json", $reference);
        }

        $command = (new Command(PHP_BINARY))
            ->argument($root . '/app/cli.php')
            ->argument('specs')
            ->argument("--version=$version")
            ->argument("--mode=$mode")
            ->argument('--git=no');
        $stdout = '';
        $stderr = '';
        $this->assertSame(0, Console::execute($command, '', $stdout, $stderr), 'Specs CLI failed');
        $this->assertSame($reference, $this->collect($directory, 'rust'));
    }

    #[RunInSeparateProcess]
    public function testTeamsContractsCoverTheServiceWithoutLoadingItsActions(): void
    {
        $command = (new Command('/usr/local/bin/appwrite-rust'))->argument('spec-routes');
        $stdout = '';
        $stderr = '';
        $this->assertSame(0, Console::execute($command, '', $stdout, $stderr), 'Rust route export failed');
        $routes = \json_decode($stdout, true, flags: JSON_THROW_ON_ERROR);
        (new SpecPlatform($routes))->init(Service::TYPE_HTTP);

        $loaded = \array_filter(\get_declared_classes(), static fn (string $class) => \str_starts_with($class, 'Appwrite\\Platform\\Modules\\Teams\\Http\\'));
        $this->assertSame([], $loaded);

        // Only now resolve PHP's reference actions. A missing write must not compare PHP to itself.
        $this->assertEqualsCanonicalizing(
            \array_keys((new TeamsService())->getActions()),
            \array_column($routes['teams'], 'name'),
        );
    }

    /** @return list<string> */
    private function outputs(string $directory): array
    {
        return \array_values(\array_diff(\scandir($directory), ['.', '..', 'php', 'rust']));
    }

    /** @return array<string, string> */
    private function collect(string $directory, string $source): array
    {
        if (!\is_dir("$directory/$source")) {
            $this->assertTrue(\mkdir("$directory/$source"));
        }

        $files = [];
        foreach ($this->outputs($directory) as $name) {
            $file = "$directory/$name";
            $destination = "$directory/$source/$name";
            $this->assertFileDoesNotExist($destination);
            $this->assertGreaterThan(0, \filesize($file));
            $files[$name] = \hash_file('sha256', $file);
            $this->assertTrue(\rename($file, $destination));
        }

        return $files;
    }
}

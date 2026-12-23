<?php

namespace Appwrite\Platform\Tasks;

use Exception;
use RuntimeException;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Platform\Action;
use Utopia\System\System;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Specs extends Action
{
    public function __construct()
    {
        $this
            ->desc('Generate Appwrite API specifications')
            ->param('version', 'latest', new Text(16), 'Spec version', true)
            ->param('mode', 'normal', new WhiteList(['normal', 'mocks']), 'Spec Mode', true)
            ->param('git', null, new Nullable(new WhiteList(['yes', 'no'])), 'Should we push to the specs repo?', optional: true)
            ->param('message', null, new Nullable(new Text(256)), 'Commit Message', optional: true)
            ->param('branch', null, new Nullable(new Text(256)), 'Target branch for PR (defaults to main)', optional: true)
            ->callback($this->action(...));
    }

    public static function getName(): string
    {
        return 'specs';
    }

    /**
     * Platforms
     *
     * @return array<string>
     */
    public static function getPlatforms(): array
    {
        return [
            APP_SDK_PLATFORM_CLIENT,
            APP_SDK_PLATFORM_SERVER,
            APP_SDK_PLATFORM_CONSOLE,
        ];
    }

    /**
     * Platforms to include in PR creation.
     * Override in a subclass to exclude specific platforms.
     *
     * @return array<string>
     */
    public static function getPlatformsForPR(): array
    {
        return static::getPlatforms();
    }

    /**
     * Build the CLI command used to regenerate SDK examples.
     * Override in a subclass to customise flags (platform, sdk, mode, etc.).
     *
     * @param string $version Spec version being generated
     */
    protected function getSdksCommand(string $version): Command
    {
        $cli = \realpath(__DIR__ . '/../../../../app') . '/cli.php';

        return (new Command('php'))
            ->argument($cli)
            ->argument('sdks')
            ->argument('--platform=*')
            ->argument('--sdk=*')
            ->argument('--version=' . $version)
            ->argument('--git=no')
            ->argument('--mode=examples');
    }

    /** Cloud supplies its own renderer while sharing mode, platform and publication handling. */
    protected function getSpecsCommand(): Command
    {
        return (new Command('/usr/local/bin/appwrite-rust'))->argument('specs');
    }

    /** @return \Generator<int, array{?string, string}> */
    private function renderDocuments(bool $mocks): \Generator
    {
        foreach ([...static::getPlatforms(), null] as $platform) {
            yield [$platform, $this->renderDocument($platform, $mocks)];
        }
    }

    private function renderDocument(?string $platform, bool $mocks): string
    {
        $preview = System::getEnv('_APP_SDK_PREVIEW', 'disabled') === 'enabled';
        $mode = $mocks ? 'mocks' : ($preview ? 'preview' : 'normal');
        $command = $this->getSpecsCommand()->argument("--mode=$mode");
        if ($platform !== null) {
            $command->argument("--platform=$platform");
        }

        $stdout = '';
        $stderr = '';
        if (Console::execute($command, '', $stdout, $stderr) !== 0 || !\str_starts_with($stdout, '{') || !\json_validate($stdout)) {
            throw new RuntimeException('Rust specification rendering failed');
        }
        return $stdout;
    }

    public function action(string $version, string $mode, ?string $git, ?string $message, ?string $branch): void
    {
        if (\is_null($git)) {
            $git = Console::confirm('Should we push specs to the appwrite/specs repo? (yes/no)');
        }

        if ($git === 'yes' && \is_null($message)) {
            $message = Console::confirm('Please enter your commit message:');
        }

        if (\is_null($branch)) {
            $branch = 'main';
        }

        $mocks = $mode === 'mocks';
        $generatedFiles = [];
        $specsDir = __DIR__ . '/../../../../app/config/specs';

        if (!is_dir($specsDir) && !@mkdir($specsDir, 0755, true) && !is_dir($specsDir)) {
            throw new Exception('Failed to create specs directory: ' . $specsDir);
        }

        try {
            foreach ($this->renderDocuments($mocks) as [$platform, $encodedSpecs]) {
                $suffix = $platform === null ? '' : '-' . $platform;
                $path = $specsDir . '/open-api3-' . ($mocks ? 'mocks' : $version) . $suffix . '.json';
                if (\file_put_contents($path, $encodedSpecs) === false) {
                    throw new Exception('Failed to save spec file: ' . $path);
                }

                $generatedFiles[realpath($path)] = $platform;
                Console::success('Saved ' . ($mocks ? 'mocks ' : '') . 'spec file: ' . realpath($path));
            }
        } catch (\RuntimeException $e) {
            Console::error('Spec generation failed: ' . $e->getMessage());
            Console::exit(1);
            return;
        }

        if ($git === 'yes') {
            $gitUrl = 'git@github.com:appwrite/specs.git';
            $gitRepoName = 'appwrite/specs';
            $gitBranch = 'feat-' . $version . '-specs';
            $repoBranch = $branch;
            $target = \realpath(__DIR__ . '/../../../../app') . '/sdks/git/specs/';
            $examplesDir = \realpath(__DIR__ . '/../../../..') . '/docs/examples/' . $version;

            Console::info("Cloning {$gitRepoName} into {$target}...");

            $stdout = '';
            $stderr = '';
            Console::execute(Command::and(
                (new Command('rm'))->flag('-rf')->argument($target),
                (new Command('mkdir'))->flag('-p')->argument($target),
                (new Command('cd'))->argument($target),
                (new Command('git'))->argument('init'),
                (new Command('git'))->argument('config')->argument('core.ignorecase')->argument('false'),
                (new Command('git'))->argument('config')->argument('pull.rebase')->argument('false'),
                (new Command('git'))->argument('remote')->argument('add')->argument('origin')->argument($gitUrl),
                (new Command('git'))->argument('fetch')->argument('origin'),
                Command::group(Command::or(
                    (new Command('git'))->argument('checkout')->flag('-f')->argument($repoBranch),
                    (new Command('git'))->argument('checkout')->flag('-b')->argument($repoBranch),
                )),
                (new Command('git'))->argument('pull')->argument('origin')->argument($repoBranch),
                Command::group(Command::or(
                    (new Command('git'))->argument('checkout')->flag('-f')->argument($gitBranch),
                    (new Command('git'))->argument('checkout')->flag('-b')->argument($gitBranch),
                )),
                Command::group(Command::or(
                    (new Command('git'))->argument('fetch')->argument('origin')->argument($gitBranch),
                    (new Command('git'))->argument('push')->flag('-u')->argument('origin')->argument($gitBranch),
                )),
                (new Command('git'))->argument('reset')->flag('--hard')->argument('origin/' . $gitBranch),
            ), '', $stdout, $stderr);

            // Copy the canonical document and the PR platforms' documents into specs/{version}/
            $prPlatforms = static::getPlatformsForPR();
            $prFiles = \array_keys(\array_filter(
                $generatedFiles,
                fn (?string $platform) => $platform === null || \in_array($platform, $prPlatforms, true)
            ));

            $specsSubDir = $mocks ? 'mocks' : $version;
            Console::execute((new Command('mkdir'))->flag('-p')->argument("{$target}/specs/{$specsSubDir}"), '', $stdout, $stderr);
            foreach ($prFiles as $file) {
                $fileName = \basename($file);
                Console::execute((new Command('cp'))->argument($file)->argument("{$target}/specs/{$specsSubDir}/{$fileName}"), '', $stdout, $stderr);
                Console::success("Copied spec file to repo: specs/{$specsSubDir}/{$fileName}");
            }

            // Regenerate SDK examples for this version
            Console::info("Regenerating SDK examples for version {$version}...");
            $sdksReturnCode = Console::execute($this->getSdksCommand($version), '', $stdout, $stderr);

            if ($sdksReturnCode !== 0) {
                Console::warning("SDK examples generation returned non-zero exit code: {$sdksReturnCode}");
                Console::warning(\trim($stdout . "\n" . $stderr));
            } else {
                Console::success("Regenerated SDK examples for version {$version}");
            }

            // Copy SDK examples for this version, filtered by PR platforms
            if (\is_dir($examplesDir)) {
                Console::execute((new Command('mkdir'))->flag('-p')->argument("{$target}/examples/{$version}"), '', $stdout, $stderr);
                $exampleFolders = \glob($examplesDir . '/*', GLOB_ONLYDIR) ?: [];
                foreach ($exampleFolders as $folder) {
                    $folderName = \basename($folder);
                    $platform = \strstr($folderName, '-', true) ?: $folderName;
                    if (!\in_array($platform, $prPlatforms, true)) {
                        Console::info("Skipping SDK examples for platform '{$platform}': examples/{$version}/{$folderName}");
                        continue;
                    }
                    Console::execute((new Command('cp'))->flag('-r')->argument($folder)->argument("{$target}/examples/{$version}/"), '', $stdout, $stderr);
                    Console::success("Copied SDK examples to repo: examples/{$version}/{$folderName}");
                }
            } else {
                Console::warning("No SDK examples found at: {$examplesDir}. Skipping examples copy.");
            }

            // Git add, commit, and push
            Console::execute(Command::and(
                (new Command('cd'))->argument($target),
                (new Command('git'))->argument('add')->flag('-A'),
                (new Command('git'))->argument('commit')->option('-m', $message),
                (new Command('git'))->argument('push')->flag('-u')->argument('origin')->argument($gitBranch),
            ), '', $stdout, $stderr);

            Console::success("Pushed specs to {$gitRepoName} on branch {$gitBranch}");

            // Create or update PR
            $prTitle = "feat: API specs update for version {$version}";
            $prBody = "This PR contains API specification updates and SDK examples for version {$version}.";

            Console::execute(Command::and(
                (new Command('cd'))->argument($target),
                (new Command('gh'))
                    ->argument('pr')
                    ->argument('create')
                    ->option('--repo', $gitRepoName)
                    ->option('--title', $prTitle)
                    ->option('--body', $prBody)
                    ->option('--base', $repoBranch)
                    ->option('--head', $gitBranch),
            ), '', $stdout, $stderr);
            $prOutput = \trim($stdout . "\n" . $stderr);

            if (\str_contains($prOutput, 'already exists')) {
                Console::warning("PR already exists for branch {$gitBranch}");
                // Try to get the existing PR URL
                Console::execute(Command::and(
                    (new Command('cd'))->argument($target),
                    (new Command('gh'))->argument('pr')->argument('view')->option('--repo', $gitRepoName)->option('--json', 'url')->option('-q', '.url'),
                ), '', $stdout, $stderr);
                $prUrl = \trim($stdout . "\n" . $stderr);
            } else {
                $prUrl = $prOutput;
            }

            // Clean up temp directory
            Console::execute(Command::and(
                (new Command('chmod'))->flag('-R')->argument('u+w')->argument($target),
                (new Command('rm'))->flag('-rf')->argument($target),
            ), '', $stdout, $stderr);
            Console::success("Removed temp directory '{$target}'");

            if (!empty($prUrl)) {
                Console::log('');
                Console::log('Pull Request Summary');
                Console::log("Specs PR: {$prUrl}");
                Console::log('');
            }
        }
    }
}

<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\SDK\Language\Android;
use Appwrite\SDK\Language\Apple;
use Appwrite\SDK\Language\ClaudePlugin;
use Appwrite\SDK\Language\CLI;
use Appwrite\SDK\Language\CodexPlugin;
use Appwrite\SDK\Language\CursorPlugin;
use Appwrite\SDK\Language\Dart;
use Appwrite\SDK\Language\DotNet;
use Appwrite\SDK\Language\Flutter;
use Appwrite\SDK\Language\Go;
use Appwrite\SDK\Language\GraphQL;
use Appwrite\SDK\Language\Kotlin;
use Appwrite\SDK\Language\Node;
use Appwrite\SDK\Language\PHP;
use Appwrite\SDK\Language\Python;
use Appwrite\SDK\Language\ReactNative;
use Appwrite\SDK\Language\REST;
use Appwrite\SDK\Language\Ruby;
use Appwrite\SDK\Language\Rust;
use Appwrite\SDK\Language\Skills;
use Appwrite\SDK\Language\Swift;
use Appwrite\SDK\Language\Unity;
use Appwrite\SDK\Language\Web;
use Appwrite\SDK\SDK;
use Appwrite\SDK\Specification\Release;
use CzProject\GitPhp\Git;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\OpenAPI\Parser;
use Utopia\OpenAPI\Specification;
use Utopia\Platform\Action;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class SDKs extends Action
{
    public static function getName(): string
    {
        return 'sdks';
    }

    public static function getPlatforms(): array
    {
        return [
            APP_SDK_PLATFORM_CLIENT,
            APP_SDK_PLATFORM_SERVER,
            APP_SDK_PLATFORM_CONSOLE,
            APP_SDK_PLATFORM_STATIC,
        ];
    }

    protected function getSupportedSDKs(): array
    {
        return \array_unique(\array_merge(...\array_values(\array_map(
            fn ($platform) => \array_column($platform['sdks'], 'key'),
            Config::getParam('sdks')
        ))));
    }

    public function __construct()
    {
        $this
            ->desc('Generate Appwrite SDKs')
            ->param('platform', null, new Nullable(new Text(256)), 'Selected Platform', optional: true)
            ->param('sdk', null, new Nullable(new Text(256)), 'Selected SDK', optional: true)
            ->param('version', null, new Nullable(new Text(256)), 'Selected SDK', optional: true)
            ->param('git', null, new Nullable(new WhiteList(['yes', 'no'])), 'Should we use git push?', optional: true)
            ->param('message', null, new Nullable(new Text(256)), 'Commit Message', optional: true)
            ->param('release', null, new Nullable(new WhiteList(['yes', 'no'])), 'Should we create releases?', optional: true)
            ->param('commit', null, new Nullable(new WhiteList(['yes', 'no'])), 'Actually create releases (yes) or dry-run (no)?', optional: true)
            ->param('sdks', null, new Nullable(new Text(256)), 'Selected SDKs', optional: true)
            ->param('mode', 'full', new WhiteList(['full', 'examples']), 'Generation mode: full (default) or examples (only generate and copy examples)', optional: true)
            ->callback($this->action(...));
    }

    public function action(?string $platform, ?string $sdk, ?string $version, ?string $git, ?string $message, ?string $release, ?string $commit, ?string $sdks, string $mode): void
    {
        $examplesOnly = ($mode === 'examples');
        $selectedPlatform = $platform;
        $selectedSDK = $sdk;

        if (! $sdks) {
            $selectedPlatform ??= Console::confirm('Choose Platform ("' . implode('", "', static::getPlatforms()) . '", comma-separated, or "*" for all):');
            $selectedSDK ??= \strtolower(Console::confirm('Choose SDK ("*" for all):'));
            $supportedSDKs = $this->getSupportedSDKs();
            if ($selectedSDK !== '*' && ! \in_array($selectedSDK, $supportedSDKs)) {
                throw new \Exception('Unknown SDK "' . $selectedSDK . '" given. Options are: ' . implode(', ', $supportedSDKs));
            }
        } else {
            $sdks = explode(',', $sdks);
        }

        $createRelease = ($release === 'yes');
        $commitRelease = ($commit === 'yes');

        if ($createRelease && $examplesOnly) {
            throw new \Exception('Cannot use --release=yes with --mode=examples');
        }

        if (! $createRelease && ! $examplesOnly) {
            $git ??= Console::confirm('Should we use git push? (yes/no)');
            $git = ($git === 'yes');

            $prUrls = [];

        } elseif ($examplesOnly) {
            $git = false;
            $prUrls = [];
        }

        if (! $createRelease) {
            $version ??= Console::confirm('Choose an Appwrite version');
        }

        $selectedPlatforms = ($selectedPlatform === '*' || $selectedPlatform === null) ? null : \array_map('trim', \explode(',', $selectedPlatform));

        if ($selectedPlatforms !== null) {
            $validPlatforms = static::getPlatforms();
            foreach ($selectedPlatforms as $p) {
                if (! \in_array($p, $validPlatforms)) {
                    throw new \Exception('Unknown platform "' . $p . '". Options are: ' . implode(', ', $validPlatforms));
                }
            }
        }

        $platforms = Config::getParam('sdks');
        foreach ($platforms as $key => $platform) {
            if ($selectedPlatforms !== null && ! \in_array($key, $selectedPlatforms) && ($sdks === null)) {
                continue;
            }

            foreach ($platform['sdks'] as $language) {
                if ($selectedSDK !== $language['key'] && $selectedSDK !== '*' && ($sdks === null || ! \in_array($language['key'], $sdks))) {
                    continue;
                }

                if (! $language['enabled']) {
                    Console::warning("{$language['name']} for {$platform['name']} is disabled");

                    continue;
                }

                Console::log('');

                if ($createRelease) {
                    Console::info("━━━ {$language['name']} SDK ({$platform['name']}, {$language['version']}) ━━━");
                    $changelog = $language['changelog'] ?? '';
                    $changelog = ($changelog) ? \file_get_contents($changelog) : '# Change Log';

                    $repoName = $language['gitUserName'] . '/' . $language['gitRepoName'];
                    $releaseVersion = $language['version'];
                    $releaseNotes = $this->extractReleaseNotes($changelog, $releaseVersion);

                    if (empty($releaseNotes)) {
                        $releaseNotes = "Release version {$releaseVersion}";
                    }

                    $releaseTitle = $releaseVersion;
                    $releaseTarget = $language['repoBranch'] ?? 'main';
                    $isPrerelease = $this->isPrerelease($releaseVersion);

                    if ($repoName === '/') {
                        Console::warning('  Not a releasable SDK, skipping');

                        continue;
                    }

                    // Check if release already exists
                    $existingReleaseUrl = $this->read(
                        (new Command('gh'))
                            ->argument('release')
                            ->argument('view')
                            ->argument($releaseVersion)
                            ->option('--repo', $repoName)
                            ->option('--json', 'url')
                            ->option('--jq', '.url')
                    );

                    if (! empty($existingReleaseUrl)) {
                        Console::warning("  Release {$releaseVersion} already exists, skipping");
                        Console::log("  {$existingReleaseUrl}");

                        continue;
                    }

                    // Check if the latest commit on the target branch already has a release
                    $latestCommitSha = $this->read(
                        (new Command('gh'))
                            ->argument('api')
                            ->argument('repos/' . $repoName . '/commits/' . $releaseTarget)
                            ->option('--jq', '.sha')
                    );

                    if (! empty($latestCommitSha)) {
                        $latestReleaseTag = $this->read(
                            (new Command('gh'))
                                ->argument('api')
                                ->argument('repos/' . $repoName . '/releases')
                                ->option('--jq', '.[0] | .tag_name')
                        );

                        if (! empty($latestReleaseTag)) {
                            // The tag name comes from GitHub, and a git tag may contain $, ` and ;
                            $tagCommitSha = $this->read(
                                (new Command('gh'))
                                    ->argument('api')
                                    ->argument('repos/' . $repoName . '/git/ref/tags/' . $latestReleaseTag)
                                    ->option('--jq', '.object.sha')
                            );

                            if (! empty($tagCommitSha) && $latestCommitSha === $tagCommitSha) {
                                Console::warning("  Latest commit already released ({$latestReleaseTag}), skipping");

                                continue;
                            }
                        }
                    }

                    $previousVersion = $this->read(
                        (new Command('gh'))
                            ->argument('release')
                            ->argument('list')
                            ->option('--repo', $repoName)
                            ->option('--limit', 1)
                            ->option('--json', 'tagName')
                            ->option('--jq', '.[0].tagName')
                    );

                    $formattedNotes = "## What's Changed\n\n";
                    $formattedNotes .= $releaseNotes . "\n\n";

                    if (! empty($previousVersion)) {
                        $formattedNotes .= '**Full Changelog**: https://github.com/' . $repoName . '/compare/' . $previousVersion . '...' . $releaseVersion;
                    } else {
                        $formattedNotes .= '**Full Changelog**: https://github.com/' . $repoName . '/releases/tag/' . $releaseVersion;
                    }

                    if (! $commitRelease) {
                        Console::info('  [DRY RUN] Would create release:');
                        Console::log("    Repository:       {$repoName}");
                        Console::log("    Version:          {$releaseVersion}");
                        Console::log("    Title:            {$releaseTitle}");
                        Console::log("    Target Branch:    {$releaseTarget}");
                        Console::log('    Prerelease:       ' . ($isPrerelease ? 'yes' : 'no'));
                        Console::log('    Previous Version: ' . ($previousVersion ?: 'N/A'));
                        Console::log('    Release Notes:');
                        Console::log('    ' . str_replace("\n", "\n    ", $formattedNotes));
                    } else {
                        Console::log("  Creating release {$releaseVersion}...");

                        $tempNotesFile = \tempnam(\sys_get_temp_dir(), 'release_notes_');
                        \file_put_contents($tempNotesFile, $formattedNotes);

                        $release = (new Command('gh'))
                            ->argument('release')
                            ->argument('create')
                            ->argument($releaseVersion)
                            ->option('--repo', $repoName)
                            ->option('--title', $releaseTitle)
                            ->option('--notes-file', $tempNotesFile)
                            ->option('--target', $releaseTarget);
                        if ($isPrerelease) {
                            $release->flag('--prerelease');
                        }

                        $stdout = '';
                        $stderr = '';
                        $releaseReturnCode = Console::execute($release, '', $stdout, $stderr);
                        $releaseOutput = \explode("\n", \trim($stdout . "\n" . $stderr));

                        \unlink($tempNotesFile);

                        if ($releaseReturnCode === 0) {
                            // Extract release URL from output
                            $releaseUrl = '';
                            foreach ($releaseOutput as $line) {
                                if (strpos($line, 'https://github.com/') !== false) {
                                    $releaseUrl = trim($line);
                                    break;
                                }
                            }

                            Console::success("  Release {$releaseVersion} created");
                            if (! empty($releaseUrl)) {
                                Console::log("  {$releaseUrl}");
                            }
                        } else {
                            $errorMessage = implode("\n", $releaseOutput);
                            Console::error("  Failed to create release: " . $errorMessage);
                        }
                    }

                    continue;
                }

                Console::info("━━━ {$language['name']} SDK ({$platform['name']}, {$version}) ━━━");
                $specFormat = $language['spec'] ?? 'openapi3';
                $release = new Release(__DIR__ . '/../../../../app/config/specs', $version);
                $spec = null;
                if ($specFormat === 'static') {
                    Console::log('  Using static SDK spec...');
                    $specification = $release->staticSpecification();
                } else {
                    Console::log('  Fetching API spec...');
                    $spec = $release->read($language['family']);
                    $specification = Parser::parse($spec);
                }
                $serverVersion = self::getServerVersion($specification);

                $cover = 'https://github.com/appwrite/appwrite/raw/main/public/images/github.png';
                $result = \realpath(__DIR__ . '/../../../../app') . '/sdks/' . $key . '-' . $language['key'];
                $resultExamples = \realpath(__DIR__ . '/../../../..') . '/docs/examples/' . $version . '/' . $key . '-' . $language['key'];
                $target = \realpath(__DIR__ . '/../../../../app') . '/sdks/git/' . $language['key'] . '/';
                $readme = \realpath(__DIR__ . '/../../../../docs/sdks/' . $language['key'] . '/README.md');
                $readme = ($readme) ? \file_get_contents($readme) : '';
                $gettingStarted = $language['gettingStarted'] ?? \realpath(__DIR__ . '/../../../../docs/sdks/' . $language['key'] . '/GETTING_STARTED.md');
                $gettingStarted = ($gettingStarted) ? \file_get_contents($gettingStarted) : '';
                $examples = \realpath(__DIR__ . '/../../../../docs/sdks/' . $language['key'] . '/EXAMPLES.md');
                $examples = ($examples) ? \file_get_contents($examples) : '';
                $changelog = $language['changelog'] ?? '';
                $changelog = ($changelog) ? \file_get_contents($changelog) : '# Change Log';
                $warning = '**This SDK targets Appwrite server version ' . $serverVersion . ' as shipped on Appwrite Cloud.** Self-hosted releases can lag behind Cloud — if you run an older self-hosted build, use a matching older SDK from [previous releases](' . $language['url'] . '/releases) when APIs differ.';
                $license = 'BSD-3-Clause';
                $licenseContent = 'Copyright (c) ' . date('Y') . ' Appwrite (https://appwrite.io) and individual contributors.
All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

    1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

    2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

    3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.';

                switch ($language['key']) {
                    case 'web':
                        $config = new Web();
                        if ($platform['key'] === APP_SDK_PLATFORM_CONSOLE) {
                            $config->setNPMPackage('@appwrite.io/console');
                            $config->setCdnPath('console');
                        } else {
                            $config->setNPMPackage('appwrite');
                            $config->setCdnPath('web');
                        }
                        break;
                    case 'cli':
                        $config = new CLI();
                        $config->setNPMPackage('appwrite-cli');
                        $config->setExecutableName('appwrite');
                        $config->setLogo("
    _                            _ _           ___   __   _____
   /_\  _ __  _ ____      ___ __(_) |_ ___    / __\ / /   \_   \
  //_\\\| '_ \| '_ \ \ /\ / / '__| | __/ _ \  / /   / /     / /\/
 /  _  \ |_) | |_) \ V  V /| |  | | ||  __/ / /___/ /___/\/ /_
 \_/ \_/ .__/| .__/ \_/\_/ |_|  |_|\__\___| \____/\____/\____/
       |_|   |_|

");
                        $config->setLogoUnescaped("
     _                            _ _           ___   __   _____
    /_\  _ __  _ ____      ___ __(_) |_ ___    / __\ / /   \_   \
   //_\\\| '_ \| '_ \ \ /\ / / '__| | __/ _ \  / /   / /     / /\/
  /  _  \ |_) | |_) \ V  V /| |  | | ||  __/ / /___/ /___/\/ /_
  \_/ \_/ .__/| .__/ \_/\_/ |_|  |_|\__\___| \____/\____/\____/
        |_|   |_|                                                ");
                        break;
                    case 'php':
                        $config = new PHP();
                        $config->setComposerVendor($language['composerVendor'] ?? 'appwrite');
                        $config->setComposerPackage($language['composerPackage'] ?? 'appwrite');
                        break;
                    case 'nodejs':
                        $config = new Node();
                        $config->setNPMPackage('node-appwrite');
                        $warning = $warning . "\n\n> This is the Node.js SDK for integrating with Appwrite from your Node.js server-side code. If you're looking to integrate from the browser, you should check [appwrite/sdk-for-web](https://github.com/appwrite/sdk-for-web)";
                        break;
                    case 'python':
                        $config = new Python();
                        $config->setPipPackage($language['pipPackage'] ?? 'appwrite');
                        $license = 'BSD License'; // license edited due to classifiers in pypi
                        break;
                    case 'ruby':
                        $config = new Ruby();
                        $config->setGemPackage('appwrite');
                        break;
                    case 'flutter':
                        $config = new Flutter();
                        $config->setPackageName('appwrite');
                        break;
                    case 'react-native':
                        $config = new ReactNative();
                        $config->setNPMPackage('react-native-appwrite');
                        break;
                    case 'dart':
                        $config = new Dart();
                        $config->setPackageName('dart_appwrite');
                        $warning = $warning . "\n\n > This is the Dart SDK for integrating with Appwrite from your Dart server-side code. If you're looking for the Flutter SDK you should check [appwrite/sdk-for-flutter](https://github.com/appwrite/sdk-for-flutter)";
                        break;
                    case 'go':
                        $config = new Go();
                        break;
                    case 'swift':
                        $config = new Swift();
                        $warning = $warning . "\n\n > This is the Swift SDK for integrating with Appwrite from your Swift server-side code. If you're looking for the Apple SDK you should check [appwrite/sdk-for-apple](https://github.com/appwrite/sdk-for-apple)";
                        break;
                    case 'apple':
                        $config = new Apple();
                        break;
                    case 'dotnet':
                        $cover = '';
                        $config = new DotNet();
                        break;
                    case 'unity':
                        $cover = '';
                        $config = new Unity();
                        $config->setPackageName('io.appwrite.unity');
                        break;
                    case 'android':
                        $config = new Android();
                        break;
                    case 'kotlin':
                        $config = new Kotlin();
                        $warning = $warning . "\n\n > This is the Kotlin SDK for integrating with Appwrite from your Kotlin server-side code. If you're looking for the Android SDK you should check [appwrite/sdk-for-android](https://github.com/appwrite/sdk-for-android)";
                        break;
                    case 'rust':
                        $config = new Rust();
                        break;
                    case 'graphql':
                        $config = new GraphQL();
                        break;
                    case 'rest':
                        $config = new REST();
                        break;
                    case 'agent-skills':
                        $config = new Skills();
                        break;
                    case 'cursor-plugin':
                        $config = new CursorPlugin();
                        break;
                    case 'claude-plugin':
                        $config = new ClaudePlugin();
                        break;
                    case 'codex-plugin':
                        $config = new CodexPlugin();
                        break;
                    default:
                        throw new \Exception('Language "' . $language['key'] . '" not supported');
                }

                Console::log($examplesOnly
                    ? '  Generating examples...'
                    : '  Generating SDK...');

                $sdk = new SDK($config, $specification);

                $sdk
                    ->setName($language['name'])
                    ->setNamespace($language['namespace'] ?? 'appwrite')
                    ->setDescription($language['description'] ?? "Appwrite is an open-source backend as a service server that abstracts and simplifies complex and repetitive development tasks behind a very simple to use REST API. Appwrite aims to help you develop your apps faster and in a more secure way. Use the {$language['name']} SDK to integrate your app with the Appwrite server to easily start interacting with all of Appwrite backend APIs and tools. For full API documentation and tutorials go to [https://appwrite.io/docs](https://appwrite.io/docs)")
                    ->setShortDescription($language['shortDescription'] ?? 'Appwrite is an open-source self-hosted backend server that abstracts and simplifies complex and repetitive development tasks behind a very simple REST API')
                    ->setLicense($license)
                    ->setLicenseContent($licenseContent)
                    ->setVersion($language['version'])
                    ->setPlatform($language['family'])
                    ->setGitURL($language['url'])
                    ->setGitRepo($language['gitUrl'])
                    ->setGitRepoName($language['gitRepoName'])
                    ->setGitUserName($language['gitUserName'])
                    ->setCoverImage($cover)
                    ->setURL('https://appwrite.io')
                    ->setWarning($warning)
                    ->setReadme($readme)
                    ->setGettingStarted($gettingStarted)
                    ->setChangelog($changelog)
                    ->setExamples($examples)
                    ->setTwitter(APP_SOCIAL_TWITTER_HANDLE)
                    ->setDiscord(APP_SOCIAL_DISCORD_CHANNEL, APP_SOCIAL_DISCORD)
                    ->setDefaultHeaders([
                        'X-Appwrite-Response-Format' => '1.8.0',
                    ])
                    ->setExclude($language['exclude'] ?? [])
                    ->setTest(false);

                // Make sure we have a clean slate.
                // Otherwise, all files in this dir will be pushed,
                // regardless of whether they were just generated or not.
                $stdout = '';
                $stderr = '';
                Console::execute((new Command('chmod'))->flag('-R')->argument('u+w')->argument($result), '', $stdout, $stderr);
                Console::execute((new Command('rm'))->flag('-rf')->argument($result), '', $stdout, $stderr);

                try {
                    $sdk->generate($result);
                    Console::success($examplesOnly
                        ? "  Examples generated at {$result}"
                        : "  SDK generated at {$result}");

                    // Preview SDKs overlay a branch's own spec on the exact spec the published SDK was built from
                    if (!$examplesOnly && $spec !== null && $key === APP_SDK_PLATFORM_CONSOLE && $language['key'] === 'web') {
                        $this->addSpec($result, $spec);
                    }
                } catch (\Throwable $exception) {
                    Console::error($exception->getMessage());
                }

                $gitUrl = $language['gitUrl'];
                $gitBranch = $language['gitBranch'];

                $repoBranch = $language['repoBranch'] ?? 'main';
                if ($git && !empty($gitUrl)) {
                    $prUrls = [];

                    $commitMessage = $message ?: "chore: update {$language['name']} SDK to {$language['version']}";

                    $pushSuccess = $this->pushToGit($language, $target, $result, $gitUrl, $gitBranch, $repoBranch, $commitMessage);

                    if ($pushSuccess) {
                        $this->createPullRequest($language, $platform['name'], $target, $gitBranch, $repoBranch, $prUrls);
                    }

                    Console::execute(Command::and(
                        (new Command('chmod'))->flag('-R')->argument('u+w')->argument($target),
                        (new Command('rm'))->flag('-rf')->argument($target),
                    ), '', $stdout, $stderr);
                    Console::log('  Cleaned up temp directory');
                }

                $this->copyExamples($language, $version, $result, $resultExamples);
            }
        }

        if (! empty($prUrls)) {
            Console::log('');
            Console::info('━━━ Pull Request Summary ━━━');
            foreach ($prUrls as $platformName => $sdks) {
                Console::log('');
                Console::info("  {$platformName}:");
                foreach ($sdks as $sdkName => $url) {
                    Console::log("    {$sdkName}: {$url}");
                }
            }
            Console::log('');
        }
    }

    private function pushToGit(array $language, string $target, string $result, string $gitUrl, string $gitBranch, string $repoBranch, string $commitMessage): bool
    {
        Console::log('  Preparing git repository...');

        $stdout = '';
        $stderr = '';

        try {
            // Init fresh repo
            Console::execute((new Command('rm'))->flag('-rf')->argument($target), '', $stdout, $stderr);
            \mkdir($target, 0755, true);

            $gitClient = new Git();
            $repo = $gitClient->init($target);

            $repo->execute('config', 'core.ignorecase', 'false');
            $repo->execute('config', 'pull.rebase', 'false');
            $repo->execute('config', 'advice.defaultBranchName', 'false');
            $repo->addRemote('origin', $gitUrl);

            // Fetch and checkout the target branch (e.g. dev) if it exists on remote,
            // otherwise create it from the base branch (e.g. main).
            // We build on top of the existing remote branch so a regular push
            // works without force-pushing against protected branches.
            $hasBranch = false;
            try {
                $repo->execute('fetch', 'origin', '--quiet', '--no-tags', '--depth', '1', $gitBranch);
                $hasBranch = true;
            } catch (\Throwable) {
                // Branch doesn't exist on remote yet
            }

            if ($hasBranch) {
                // Squash merges leave the target branch diverged, so start from the base and keep the target as a parent for a fast-forward push
                $repo->execute('fetch', 'origin', '--quiet', '--no-tags', '--depth', '1', $repoBranch);
                $repo->execute('checkout', '-f', '-B', $gitBranch, 'FETCH_HEAD');
                $repo->execute('merge', '--quiet', '-s', 'ours', '--allow-unrelated-histories', '--no-edit', 'origin/' . $gitBranch);
            } else {
                // Fetch base branch to create the target branch from it
                try {
                    $repo->execute('fetch', 'origin', '--quiet', '--no-tags', '--depth', '1', $repoBranch);
                    $repo->execute('checkout', '-f', $repoBranch);
                } catch (\Throwable) {
                    $repo->execute('checkout', '-b', $repoBranch);
                }
                $repo->execute('checkout', '-b', $gitBranch);
            }

            // Backup .github before cleaning working tree
            $githubDir = $target . '/.github';
            $githubBackup = \sys_get_temp_dir() . '/.github-backup-' . \getmypid();
            $hasGithubDir = \is_dir($githubDir);
            if ($hasGithubDir) {
                Console::execute((new Command('cp'))->flag('-r')->argument($githubDir)->argument($githubBackup), '', $stdout, $stderr);
            }

            // Clean working tree
            try {
                $repo->execute('rm', '-rf', '--cached', '.');
            } catch (\Throwable) {
            }
            try {
                $repo->execute('clean', '-fdx', '-e', '.git', '-e', '.github');
            } catch (\Throwable) {
            }

            // Copy generated SDK and restore .github
            Console::execute((new Command('cp'))->flag('-r')->argument($result . '/.')->argument($target . '/'), '', $stdout, $stderr);

            if ($hasGithubDir && \is_dir($githubBackup)) {
                Console::execute((new Command('cp'))->flag('-rn')->argument($githubBackup . '/.github')->argument($target . '/'), '', $stdout, $stderr);
                Console::execute((new Command('rm'))->flag('-rf')->argument($githubBackup), '', $stdout, $stderr);
            }

            // Stage, commit, push
            $repo->addAllChanges();

            if ($repo->hasChanges()) {
                $repo->commit($commitMessage);
            } else {
                Console::log('  No changes to commit, SDK is up to date');
                if (!$hasBranch) {
                    return true;
                }
            }

            $repo->execute('push', '-u', 'origin', $gitBranch, '--quiet');
        } catch (\Throwable $e) {
            Console::warning("  Git push failed: " . $e->getMessage());
            return false;
        }

        Console::success("  Pushed to {$gitUrl}");
        return true;
    }

    private function createPullRequest(array $language, string $platformName, string $target, string $gitBranch, string $repoBranch, array &$prUrls): void
    {
        $prTitle = "feat: {$language['name']} SDK update for version {$language['version']}";
        $prBody = "This PR contains updates to the {$language['name']} SDK for version {$language['version']}.";
        $repoName = $language['gitUserName'] . '/' . $language['gitRepoName'];

        Console::log('  Creating pull request...');

        $pr = Command::and(
            (new Command('cd'))->argument($target),
            (new Command('gh'))
                ->argument('pr')
                ->argument('create')
                ->option('--repo', $repoName)
                ->option('--title', $prTitle)
                ->option('--body', $prBody)
                ->option('--base', $repoBranch)
                ->option('--head', $gitBranch),
        );

        $stdout = '';
        $stderr = '';
        $prReturnCode = Console::execute($pr, '', $stdout, $stderr);
        $prOutput = \explode("\n", \trim($stdout . "\n" . $stderr));

        if ($prReturnCode === 0) {
            Console::success("  Pull request created");
            foreach ($prOutput as $line) {
                if (\str_starts_with(trim($line), 'https://')) {
                    $prUrls[$platformName][$language['name']] = trim($line);
                    break;
                }
            }
        } else {
            $errorMessage = implode("\n", $prOutput);
            if (strpos($errorMessage, 'already exists') === false) {
                Console::error("  Failed to create pull request: " . $errorMessage);
            } else {
                // Extract PR URL from the error output (gh includes it in "already exists" messages)
                $existingPrUrl = '';
                foreach ($prOutput as $line) {
                    $start = \strpos($line, 'https://github.com/');
                    if ($start === false) {
                        continue;
                    }
                    $url = \rtrim(\strtok(\substr($line, $start), " \t"), '.,;:)');
                    $pull = \strrpos($url, '/pull/');
                    if ($pull !== false && \ctype_digit(\substr($url, $pull + \strlen('/pull/')))) {
                        $existingPrUrl = $url;
                        break;
                    }
                }

                $this->updateExistingPr($repoName, $gitBranch, $prTitle, $prBody, $platformName, $language['name'], $prUrls, $existingPrUrl);
            }
        }
    }

    private static function getServerVersion(Specification $specification): string
    {
        return \implode('.', \array_slice(\explode('.', $specification->info->version), 0, 2)) . '.x';
    }

    /**
     * Ship the spec an SDK was generated from inside its package, as `spec.json`
     */
    private function addSpec(string $result, string $spec): void
    {
        if (\file_put_contents($result . '/spec.json', $spec) === false) {
            throw new \Exception('Failed to write ' . $result . '/spec.json');
        }

        $path = $result . '/package.json';
        $contents = \file_get_contents($path);
        if ($contents === false) {
            throw new \Exception('Failed to read ' . $path);
        }
        $package = \json_decode($contents, flags: JSON_THROW_ON_ERROR);

        if (!\in_array('spec.json', $package->files, true)) {
            $package->files[] = 'spec.json';
        }
        $package->exports->{'./spec.json'} = './spec.json';

        $encoded = \json_encode($package, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n";
        if (\file_put_contents($path, $encoded) === false) {
            throw new \Exception('Failed to write ' . $path);
        }

        Console::success('  Spec added at ' . $result . '/spec.json');
    }

    private function copyExamples(array $language, string $version, string $result, string $resultExamples): void
    {
        $docDirectories = $language['docDirectories'] ?? [''];

        if ($version === 'latest') {
            return;
        }

        foreach ($docDirectories as $languageTitle => $path) {
            $languagePath = strtolower($languageTitle !== 0 ? '/' . $languageTitle : '');
            $examplesSource = $result . '/docs/examples' . $languagePath;

            if (! \is_dir($examplesSource)) {
                Console::warning("  No code examples found at: {$examplesSource}");

                continue;
            }

            $stdout = '';
            $stderr = '';
            Console::execute(Command::and(
                (new Command('mkdir'))->flag('-p')->argument($resultExamples . $languagePath),
                (new Command('cp'))->flag('-r')->argument($examplesSource)->argument($resultExamples),
            ), '', $stdout, $stderr);
            $label = \is_string($languageTitle) ? " ({$languageTitle})" : '';
            Console::success("  Examples{$label} copied to {$resultExamples}{$languagePath}");
        }
    }

    /**
     * Extract release notes from changelog for a specific version
     */
    private function extractReleaseNotes(string $changelog, string $version): string
    {
        if (empty($changelog)) {
            return '';
        }

        $notes = null;
        $lines = explode("\n", $changelog);
        $last = count($lines) - 1;
        foreach ($lines as $index => $line) {
            $isHeader = str_starts_with($line, '#');
            $title = $isHeader ? substr($line, str_starts_with($line, '##') ? 2 : 1) : '';
            $isHeader = $isHeader && ($title === '' ? $index < $last : str_contains(" \t\r\v\f", $title[0]));

            if ($notes === null) {
                // Changelog version header: ## 0.14.0
                if ($isHeader && str_starts_with($line, '##') && trim($title) === $version) {
                    $notes = [];
                }
                continue;
            }

            if ($isHeader) {
                break;
            }

            $notes[] = $line;
        }

        return trim(implode("\n", $notes ?? []));
    }

    private function isPrerelease(string $version): bool
    {
        $core = strstr($version, '-', true);
        if ($core === false) {
            return false;
        }

        $parts = explode('.', str_starts_with($core, 'v') ? substr($core, 1) : $core);

        return count($parts) === 3 && array_all($parts, fn (string $part) => ctype_digit($part));
    }

    private function updateExistingPr(string $repoName, string $gitBranch, string $prTitle, string $prBody, string $platformName, string $sdkName, array &$prUrls, string $existingPrUrl = ''): void
    {
        Console::log('  Pull request already exists, updating...');

        $prNumber = '';
        $prUrl = '';

        // Try extracting from the gh pr create error output first (free, no API call)
        $pull = empty($existingPrUrl) ? false : strrpos($existingPrUrl, '/pull/');
        $number = $pull === false ? '' : substr($existingPrUrl, $pull + strlen('/pull/'));
        if (ctype_digit($number)) {
            $prNumber = $number;
            $prUrl = $existingPrUrl;
        }

        // Otherwise, look it up via gh pr list
        if (empty($prNumber)) {
            $pr = $this->read(
                (new Command('gh'))
                    ->argument('pr')
                    ->argument('list')
                    ->option('--repo', $repoName)
                    ->option('--head', $gitBranch)
                    ->option('--json', 'number,url')
                    ->option('--jq', '.[0] | (.number|tostring) + " " + .url')
            );

            if (! empty($pr)) {
                $parts = \explode(' ', $pr, 2);
                $prNumber = $parts[0];
                $prUrl = $parts[1] ?? '';
            }
        }

        if (empty($prNumber)) {
            Console::error("  Failed to find existing PR for branch {$gitBranch}");
            return;
        }

        $update = (new Command('gh'))
            ->argument('api')
            ->option('--method', 'PATCH')
            ->option('-H', 'Accept: application/vnd.github+json')
            ->option('-H', 'X-GitHub-Api-Version: 2022-11-28')
            ->argument("/repos/{$repoName}/pulls/{$prNumber}")
            ->option('-f', 'title=' . $prTitle)
            ->option('-f', 'body=' . $prBody);

        $stdout = '';
        $stderr = '';
        if (Console::execute($update, '', $stdout, $stderr) !== 0) {
            Console::error("  Failed to update pull request: " . \trim($stdout . "\n" . $stderr));
            return;
        }

        Console::success("  Pull request updated");

        if (! empty($prUrl)) {
            $prUrls[$platformName][$sdkName] = $prUrl;
        }
    }

    /**
     * What a command printed, or nothing when it failed
     */
    private function read(Command $command): string
    {
        $stdout = '';
        $stderr = '';

        return Console::execute($command, '', $stdout, $stderr) === 0 ? \trim($stdout) : '';
    }
}

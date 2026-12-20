<?php

namespace Appwrite\Deployment;

use Swoole\Coroutine\WaitGroup;
use Utopia\Config\Config;
use Utopia\Config\Exception\Parse;
use Utopia\Config\Parser\Dotenv;
use Utopia\Detector\Detection\Framework\Analog;
use Utopia\Detector\Detection\Framework\Angular;
use Utopia\Detector\Detection\Framework as FrameworkDetection;
use Utopia\Detector\Detection\Framework\Astro;
use Utopia\Detector\Detection\Framework\Django;
use Utopia\Detector\Detection\Framework\Express;
use Utopia\Detector\Detection\Framework\Flask;
use Utopia\Detector\Detection\Framework\Flutter;
use Utopia\Detector\Detection\Framework\Lynx;
use Utopia\Detector\Detection\Framework\NestJs;
use Utopia\Detector\Detection\Framework\NextJs;
use Utopia\Detector\Detection\Framework\Nuxt;
use Utopia\Detector\Detection\Framework\React;
use Utopia\Detector\Detection\Framework\ReactNative;
use Utopia\Detector\Detection\Framework\Remix;
use Utopia\Detector\Detection\Framework\Svelte;
use Utopia\Detector\Detection\Framework\SvelteKit;
use Utopia\Detector\Detection\Framework\TanStackStart;
use Utopia\Detector\Detection\Framework\Vue;
use Utopia\Detector\Detection\Mobile\Android as MobileAndroid;
use Utopia\Detector\Detection\Mobile\Flutter as MobileFlutter;
use Utopia\Detector\Detection\Mobile\Ios as MobileIos;
use Utopia\Detector\Detection\Mobile\ReactNative as MobileReactNative;
use Utopia\Detector\Detection\Packager\NPM;
use Utopia\Detector\Detection\Packager\PNPM;
use Utopia\Detector\Detection\Packager\Yarn;
use Utopia\Detector\Detection\Rendering\SSR;
use Utopia\Detector\Detection\Rendering\XStatic;
use Utopia\Detector\Detection\Runtime as RuntimeDetection;
use Utopia\Detector\Detection\Runtime\Bun;
use Utopia\Detector\Detection\Runtime\CPP;
use Utopia\Detector\Detection\Runtime\Dart;
use Utopia\Detector\Detection\Runtime\Deno;
use Utopia\Detector\Detection\Runtime\Dotnet;
use Utopia\Detector\Detection\Runtime\Java;
use Utopia\Detector\Detection\Runtime\Node;
use Utopia\Detector\Detection\Runtime\PHP;
use Utopia\Detector\Detection\Runtime\Python;
use Utopia\Detector\Detection\Runtime\Ruby;
use Utopia\Detector\Detection\Runtime\Swift;
use Utopia\Detector\Detector\Framework;
use Utopia\Detector\Detector\Mobile;
use Utopia\Detector\Detector\Packager;
use Utopia\Detector\Detector\Rendering;
use Utopia\Detector\Detector\Runtime;
use Utopia\Detector\Detector\Strategy;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\FileNotFound;

/**
 * Detects how a repository is built from its files on the VCS provider, and a
 * site's rendering mode from its build output.
 */
final class Detection
{
    /**
     * Manifests read for mobile detection, keyed by the root entry that must exist first.
     */
    private const array MANIFESTS = [
        'package.json' => ['package.json' => Mobile::INPUT_PACKAGES],
        'pubspec.yaml' => ['pubspec.yaml' => Mobile::INPUT_PACKAGES],
        'build.gradle' => ['build.gradle' => Mobile::INPUT_GRADLE],
        'build.gradle.kts' => ['build.gradle.kts' => Mobile::INPUT_GRADLE],
        'settings.gradle' => ['settings.gradle' => Mobile::INPUT_GRADLE],
        'settings.gradle.kts' => ['settings.gradle.kts' => Mobile::INPUT_GRADLE],
        'app' => [
            'app/build.gradle' => Mobile::INPUT_GRADLE,
            'app/build.gradle.kts' => Mobile::INPUT_GRADLE,
        ],
        'gradle' => ['gradle/libs.versions.toml' => Mobile::INPUT_GRADLE],
    ];

    /**
     * @param string $prefix Prepended to a file name to get its path in the repository
     */
    public function __construct(
        private Git $vcs,
        private string $owner,
        private string $repository,
        private string $prefix = '',
    ) {
    }

    /**
     * @param array<string> $files
     */
    public function packager(array $files): string
    {
        $detector = new Packager();
        foreach ($files as $file) {
            $detector->addInput($file);
        }
        $detector
            ->addOption(new Yarn())
            ->addOption(new PNPM())
            ->addOption(new NPM());

        return $detector->detect()?->getName() ?? 'npm';
    }

    /**
     * @param array<string> $files
     */
    public function framework(array $files, string $packager): ?FrameworkDetection
    {
        $packages = '';
        try {
            $content = $this->vcs->getRepositoryContent($this->owner, $this->repository, $this->prefix . 'package.json');
            $packages = $content['content'] ?? '';
        } catch (FileNotFound) {
            // Continue detection without package.json
        }

        $detector = new Framework($packager);
        $detector->addInput($packages, Framework::INPUT_PACKAGES);
        foreach ($files as $file) {
            $detector->addInput($file, Framework::INPUT_FILE);
        }

        $detector
            ->addOption(new Analog())
            ->addOption(new Angular())
            ->addOption(new Astro())
            ->addOption(new Flutter())
            ->addOption(new Lynx())
            ->addOption(new NextJs())
            ->addOption(new Nuxt())
            ->addOption(new React())
            ->addOption(new ReactNative())
            ->addOption(new Remix())
            ->addOption(new Svelte())
            ->addOption(new SvelteKit())
            ->addOption(new TanStackStart())
            ->addOption(new Vue());

        return $detector->detect();
    }

    /**
     * The mobile toolchain an app builds with, or an empty string when none is found.
     *
     * @param array<string> $files
     */
    public function mobile(array $files): string
    {
        $detector = new Mobile();
        foreach ($files as $file) {
            $detector->addInput($file, Mobile::INPUT_FILE);
        }

        foreach (self::MANIFESTS as $entry => $manifests) {
            if (!\in_array($entry, $files, true)) {
                continue;
            }

            foreach ($manifests as $path => $input) {
                try {
                    $content = $this->vcs->getRepositoryContent($this->owner, $this->repository, $this->prefix . $path);
                    $detector->addInput($content['content'] ?? '', $input);
                } catch (FileNotFound) {
                    continue;
                }
            }
        }

        $detector
            ->addOption(new MobileFlutter())
            ->addOption(new MobileReactNative())
            ->addOption(new MobileAndroid())
            ->addOption(new MobileIos());

        return $detector->detect()?->getName() ?? '';
    }

    /**
     * @param array<string> $files
     * @param array<string> $languages
     */
    public function runtime(array $files, array $languages, string $packager): ?RuntimeDetection
    {
        $strategies = [
            new Strategy(Strategy::FILEMATCH),
            new Strategy(Strategy::LANGUAGES),
            new Strategy(Strategy::EXTENSION),
        ];

        foreach ($strategies as $strategy) {
            $detector = new Runtime($strategy, $packager);

            $inputs = $strategy->getValue() === Strategy::LANGUAGES ? $languages : $files;
            foreach ($inputs as $input) {
                $detector->addInput($input);
            }

            $detector
                ->addOption(new Node())
                ->addOption(new Bun())
                ->addOption(new Deno())
                ->addOption(new PHP())
                ->addOption(new Python())
                ->addOption(new Dart())
                ->addOption(new Swift())
                ->addOption(new Ruby())
                ->addOption(new Java())
                ->addOption(new CPP())
                ->addOption(new Dotnet());

            $runtime = $detector->detect();

            if (!\is_null($runtime)) {
                return $runtime;
            }
        }

        return null;
    }

    /**
     * The web framework a function repository is an app of, such as `express`, or an empty
     * string when none is found or the framework does not run on the detected runtime.
     *
     * @param array<string> $files
     */
    public function functionFramework(array $files, string $packager, string $runtime): string
    {
        $detector = new Framework($packager);
        foreach (['package.json', 'requirements.txt'] as $manifest) {
            if (!\in_array($manifest, $files, true)) {
                continue;
            }
            try {
                $content = $this->vcs->getRepositoryContent($this->owner, $this->repository, $this->prefix . $manifest);
                $detector->addInput($content['content'] ?? '', Framework::INPUT_PACKAGES);
            } catch (FileNotFound) {
                // Listed but gone: detect from the rest
            }
        }
        foreach ($files as $file) {
            $detector->addInput($file, Framework::INPUT_FILE);
        }

        $detector
            ->addOption(new Express())
            ->addOption(new NestJs())
            ->addOption(new Flask())
            ->addOption(new Django());

        $framework = $detector->detect()?->getName() ?? '';
        $frameworks = Config::getParam('functionFrameworks');

        if (!\in_array($runtime, $frameworks[$framework]['runtimes'] ?? [], true)) {
            return '';
        }

        return $framework;
    }

    /**
     * Variables suggested by the repository's .env files.
     *
     * @param array<string> $files
     * @return array<array{name: string, value: mixed}>
     */
    public function variables(array $files): array
    {
        $wg = new WaitGroup();
        $envs = [];
        foreach ($files as $file) {
            if (!\str_starts_with($file, '.env')) {
                continue;
            }

            $wg->add();
            go(function () use ($file, $wg, &$envs) {
                try {
                    $content = $this->vcs->getRepositoryContent($this->owner, $this->repository, $this->prefix . $file);

                    try {
                        $parsed = (new Dotenv())->parse($content['content'] ?? '');
                        foreach ($parsed as $name => $value) {
                            // The parser maps a literal null to null; suggest it as the text the file holds
                            $envs[$name] = $value ?? 'null';
                        }
                    } catch (Parse) {
                        // Silence error, so rest of endpoint can return
                    }
                } finally {
                    $wg->done();
                }
            });
        }
        $wg->wait();

        $variables = [];
        foreach ($envs as $name => $value) {
            $variables[] = [
                'name' => $name,
                'value' => $value,
            ];
        }

        return $variables;
    }

    /**
     * A site's rendering mode (ssr or static) from its build-output file listing.
     *
     * @param array<string> $files
     */
    public static function rendering(string $framework, array $files): object
    {
        $files = \array_map(\trim(...), $files);
        $files = \array_filter($files);
        $files = \array_map(fn ($file) => \str_starts_with($file, './') ? \substr($file, 2) : $file, $files);

        $detector = new Rendering($framework);
        foreach ($files as $file) {
            $detector->addInput($file);
        }

        return $detector
            ->addOption(new SSR())
            ->addOption(new XStatic())
            ->detect();
    }
}

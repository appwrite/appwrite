<?php

namespace Appwrite\Deployment;

use Utopia\Detector\Detection\Framework\Analog;
use Utopia\Detector\Detection\Framework\Angular;
use Utopia\Detector\Detection\Framework as FrameworkDetection;
use Utopia\Detector\Detection\Framework\Astro;
use Utopia\Detector\Detection\Framework\Flutter;
use Utopia\Detector\Detection\Framework\Lynx;
use Utopia\Detector\Detection\Framework\NextJs;
use Utopia\Detector\Detection\Framework\Nuxt;
use Utopia\Detector\Detection\Framework\React;
use Utopia\Detector\Detection\Framework\ReactNative;
use Utopia\Detector\Detection\Framework\Remix;
use Utopia\Detector\Detection\Framework\Svelte;
use Utopia\Detector\Detection\Framework\SvelteKit;
use Utopia\Detector\Detection\Framework\TanStackStart;
use Utopia\Detector\Detection\Framework\Vue;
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
use Utopia\Detector\Detector\Packager;
use Utopia\Detector\Detector\Rendering;
use Utopia\Detector\Detector\Runtime;
use Utopia\Detector\Detector\Strategy;

/**
 * Detects how to deploy a repository: its package manager, site framework and
 * function runtime from its file listing, and a site's rendering mode (ssr or
 * static) from its build-output file listing.
 */
final class Detection
{
    /**
     * The package manager a repository uses, or npm when its files name none.
     *
     * @param array<string> $files
     */
    public static function packager(array $files): string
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
     * The site framework a repository is an app of, from its package.json and files.
     *
     * @param array<string> $files
     */
    public static function framework(string $packager, string $packages, array $files): ?FrameworkDetection
    {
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
     * The function runtime a repository is written for, trying its well-known
     * files first, then the languages its provider reports, then file extensions.
     *
     * @param array<string> $files
     * @param array<string> $languages
     */
    public static function runtime(string $packager, array $files, array $languages): ?RuntimeDetection
    {
        foreach ([Strategy::FILEMATCH, Strategy::LANGUAGES, Strategy::EXTENSION] as $strategy) {
            $detector = new Runtime(new Strategy($strategy), $packager);
            foreach ($strategy === Strategy::LANGUAGES ? $languages : $files as $input) {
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

            if ($runtime !== null) {
                return $runtime;
            }
        }

        return null;
    }

    /**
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

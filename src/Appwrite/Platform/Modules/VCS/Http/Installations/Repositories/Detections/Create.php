<?php

namespace Appwrite\Platform\Modules\VCS\Http\Installations\Repositories\Detections;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\InstallationTokens;
use Appwrite\Vcs\Validator\Directory;
use Swoole\Coroutine\WaitGroup;
use Utopia\Config\Config;
use Utopia\Config\Exception\Parse;
use Utopia\Config\Parser\Dotenv as ConfigDotenv;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Detector\Detection\Framework\Analog;
use Utopia\Detector\Detection\Framework\Angular;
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
use Utopia\Detector\Detector\Mobile as MobileDetector;
use Utopia\Detector\Detector\Packager;
use Utopia\Detector\Detector\Runtime;
use Utopia\Detector\Detector\Strategy;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\FileNotFound;
use Utopia\VCS\Exception\RepositoryNotFound;

class Create extends Action
{
    use HTTP;

    private const array MANIFESTS = [
        'package.json' => ['package.json' => MobileDetector::INPUT_PACKAGES],
        'pubspec.yaml' => ['pubspec.yaml' => MobileDetector::INPUT_PACKAGES],
        'build.gradle' => ['build.gradle' => MobileDetector::INPUT_GRADLE],
        'build.gradle.kts' => ['build.gradle.kts' => MobileDetector::INPUT_GRADLE],
        'settings.gradle' => ['settings.gradle' => MobileDetector::INPUT_GRADLE],
        'settings.gradle.kts' => ['settings.gradle.kts' => MobileDetector::INPUT_GRADLE],
        'app' => [
            'app/build.gradle' => MobileDetector::INPUT_GRADLE,
            'app/build.gradle.kts' => MobileDetector::INPUT_GRADLE,
        ],
        'gradle' => ['gradle/libs.versions.toml' => MobileDetector::INPUT_GRADLE],
    ];

    public static function getName()
    {
        return 'createRepositoryDetection';
    }

    public function __construct()
    {
        // Mobile detection is offered only while the operator enables Distribution
        $distribution = System::getEnv('_APP_DISTRIBUTION', 'disabled') === 'enabled';
        $types = ['runtime', 'framework', ...($distribution ? ['distribution'] : [])];

        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/vcs/github/installations/:installationId/detections')
            ->httpAlias('/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId/detection')
            ->desc('Create repository detection')
            ->groups(['api', 'vcs'])
            ->label('scope', 'vcs.write')
            ->label('resourceType', RESOURCE_TYPE_VCS)
            ->label('sdk', new Method(
                namespace: 'vcs',
                group: 'repositories',
                name: 'createRepositoryDetection',
                description: '/docs/references/vcs/create-repository-detection.md',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: [
                            Response::MODEL_DETECTION_RUNTIME,
                            Response::MODEL_DETECTION_FRAMEWORK,
                            ...($distribution ? [Response::MODEL_DETECTION_DISTRIBUTION] : []),
                        ],
                    ),
                ]
            ))
            ->param('installationId', '', new Text(256), 'Installation Id')
            ->param('providerRepositoryId', '', new Text(256), 'Repository Id')
            ->param('type', '', new WhiteList($types), 'Detector type. Must be one of the following: ' . \implode(', ', $types), enum: new Enum(name: 'VCSDetectionType'))
            ->param('providerRootDirectory', '', new Directory(256), 'Path to Root Directory', true)
            ->inject('vcsFactory')
            ->inject('installationTokens')
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $installationId,
        string $providerRepositoryId,
        string $type,
        string $providerRootDirectory,
        VcsFactory $vcsFactory,
        InstallationTokens $installationTokens,
        Response $response,
        Database $dbForPlatform,
        Document $project
    ) {
        $installation = $dbForPlatform->getDocument('installations', $installationId);

        if ($installation->isEmpty()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        if ($installation->getAttribute('projectInternalId') !== $project->getSequence()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        $installation = $installationTokens->refreshForInstallation($installation, $dbForPlatform, $vcsFactory);
        $providerInstallationId = $installation->getAttribute('providerInstallationId');
        $vcs = $vcsFactory->fromInstallation($installation);

        $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);
        try {
            $repositoryName = $vcs->getRepositoryName($providerRepositoryId);
            if (empty($repositoryName)) {
                throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
            }
        } catch (RepositoryNotFound $e) {
            throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
        }

        $files = $vcs->listRepositoryContents($owner, $repositoryName, $providerRootDirectory);
        $files = \array_column($files, 'name');

        $detector = new Packager();
        foreach ($files as $file) {
            $detector->addInput($file);
        }
        $detector
            ->addOption(new Yarn())
            ->addOption(new PNPM())
            ->addOption(new NPM());
        $detection = $detector->detect();

        $packager = !\is_null($detection) ? $detection->getName() : 'npm';

        if ($type === 'framework') {
            $packages = '';
            try {
                $contentResponse = $vcs->getRepositoryContent($owner, $repositoryName, \rtrim($providerRootDirectory, '/') . '/package.json');
                $packages = $contentResponse['content'] ?? '';
            } catch (FileNotFound $e) {
                // Continue detection without package.json
            }

            $output = new Document([
                'framework' => '',
                'installCommand' => '',
                'buildCommand' => '',
                'outputDirectory' => '',
            ]);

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

            $framework = $detector->detect();

            if (!\is_null($framework)) {
                $output->setAttribute('installCommand', $framework->getInstallCommand());
                $output->setAttribute('buildCommand', $framework->getBuildCommand());
                $output->setAttribute('outputDirectory', $framework->getOutputDirectory());
                $framework = $framework->getName();
            } else {
                $framework = 'other';
                $output->setAttribute('installCommand', '');
                $output->setAttribute('buildCommand', '');
                $output->setAttribute('outputDirectory', '');
            }

            $frameworks = Config::getParam('frameworks');
            if (!\in_array($framework, \array_keys($frameworks), true)) {
                $framework = 'other';
            }
            $output->setAttribute('framework', $framework);
        } elseif ($type === 'distribution') {
            $output = new Document([
                'framework' => $this->detectMobile($vcs, $owner, $repositoryName, $providerRootDirectory, $files),
            ]);
        } else {
            $languages = $vcs->listRepositoryLanguages($owner, $repositoryName);
            $output = new Document([
                'runtime' => '',
                'commands' => '',
                'entrypoint' => '',
                'framework' => '',
            ]);

            $strategies = [
                new Strategy(Strategy::FILEMATCH),
                new Strategy(Strategy::LANGUAGES),
                new Strategy(Strategy::EXTENSION),
            ];

            foreach ($strategies as $strategy) {
                $detector = new Runtime($strategy, $packager);

                if ($strategy->getValue() === Strategy::LANGUAGES) {
                    foreach ($languages as $language) {
                        $detector->addInput($language);
                    }
                } else {
                    foreach ($files as $file) {
                        $detector->addInput($file);
                    }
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
                    $output->setAttribute('commands', $runtime->getCommands());
                    $output->setAttribute('entrypoint', $runtime->getEntrypoint());
                    $runtime = $runtime->getName();
                    break;
                }
            }

            if (!empty($runtime)) {
                $runtimes = Config::getParam('runtimes');
                $runtimeWithVersion = '';
                foreach ($runtimes as $runtimeKey => $runtimeConfig) {
                    if ($runtimeConfig['key'] === $runtime) {
                        $runtimeWithVersion = $runtimeKey;
                    }
                }

                if (empty($runtimeWithVersion)) {
                    throw new Exception(Exception::FUNCTION_RUNTIME_NOT_DETECTED);
                }

                $output->setAttribute('runtime', $runtimeWithVersion);
                $output->setAttribute('framework', $this->detectFunctionFramework($vcs, $owner, $repositoryName, $providerRootDirectory, $files, $packager, $runtimeWithVersion));
            } else {
                throw new Exception(Exception::FUNCTION_RUNTIME_NOT_DETECTED);
            }
        }

        $wg = new WaitGroup();
        $envs = [];
        foreach ($files as $file) {
            if (!(\str_starts_with($file, '.env'))) {
                continue;
            }

            $wg->add();
            go(function () use ($vcs, $owner, $repositoryName, $providerRootDirectory, $file, $wg, &$envs) {
                try {
                    $contentResponse = $vcs->getRepositoryContent($owner, $repositoryName, \rtrim($providerRootDirectory, '/') . '/' . $file);
                    $envFile = $contentResponse['content'] ?? '';

                    $configAdapter = new ConfigDotenv();
                    try {
                        $envObject = $configAdapter->parse($envFile);
                        foreach ($envObject as $envName => $envValue) {
                            // The parser maps a literal null to null; suggest it as the text the file holds
                            $envs[$envName] = $envValue ?? 'null';
                        }
                    } catch (Parse $err) {
                        // Silence error, so rest of endpoint can return
                    }
                } finally {
                    $wg->done();
                }
            });
        }
        $wg->wait();

        $variables = [];
        foreach ($envs as $key => $value) {
            $variables[] = [
                'name' => $key,
                'value' => $value,
            ];
        }

        $output->setAttribute('type', $type);
        $output->setAttribute('variables', $variables);

        $response->dynamic($output, match ($type) {
            'framework' => Response::MODEL_DETECTION_FRAMEWORK,
            'distribution' => Response::MODEL_DETECTION_DISTRIBUTION,
            default => Response::MODEL_DETECTION_RUNTIME,
        });
    }

    /**
     * @param array<string> $files
     */
    private function detectMobile(Git $vcs, string $owner, string $repositoryName, string $providerRootDirectory, array $files): string
    {
        $detector = new MobileDetector();
        foreach ($files as $file) {
            $detector->addInput($file, MobileDetector::INPUT_FILE);
        }

        foreach (self::MANIFESTS as $entry => $manifests) {
            if (!\in_array($entry, $files, true)) {
                continue;
            }

            foreach ($manifests as $path => $input) {
                try {
                    $contentResponse = $vcs->getRepositoryContent($owner, $repositoryName, \rtrim($providerRootDirectory, '/') . '/' . $path);
                    $detector->addInput($contentResponse['content'] ?? '', $input);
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
     * The web framework a function repository is an app of, such as `express`, or an empty
     * string when none is found or the framework does not run on the detected runtime.
     *
     * @param array<string> $files
     */
    private function detectFunctionFramework(Git $vcs, string $owner, string $repositoryName, string $providerRootDirectory, array $files, string $packager, string $runtime): string
    {
        $detector = new Framework($packager);
        foreach (['package.json', 'requirements.txt'] as $manifest) {
            if (!\in_array($manifest, $files, true)) {
                continue;
            }
            try {
                $content = $vcs->getRepositoryContent($owner, $repositoryName, \rtrim($providerRootDirectory, '/') . '/' . $manifest);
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
}

<?php

namespace Appwrite\Platform\Modules\VCS\Http\Installations\Repositories\Detections;

use Appwrite\Deployment\Detection;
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
use Utopia\Detector\Detection\Framework\Django;
use Utopia\Detector\Detection\Framework\Express;
use Utopia\Detector\Detection\Framework\Flask;
use Utopia\Detector\Detection\Framework\NestJs;
use Utopia\Detector\Detector\Framework;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\FileNotFound;
use Utopia\VCS\Exception\RepositoryNotFound;

class Create extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'createRepositoryDetection';
    }

    public function __construct()
    {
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
                        ],
                    ),
                ]
            ))
            ->param('installationId', '', new Text(256), 'Installation Id')
            ->param('providerRepositoryId', '', new Text(256), 'Repository Id')
            ->param('type', '', new WhiteList(['runtime', 'framework']), 'Detector type. Must be one of the following: runtime, framework', enum: new Enum(name: 'VCSDetectionType'))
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
        $packager = Detection::packager($files);

        if ($type === 'framework') {
            $packages = '';
            try {
                $contentResponse = $vcs->getRepositoryContent($owner, $repositoryName, \rtrim($providerRootDirectory, '/') . '/package.json');
                $packages = $contentResponse['content'] ?? '';
            } catch (FileNotFound $e) {
                // Continue detection without package.json
            }

            $framework = Detection::framework($packager, $packages, $files);
            $name = $framework?->getName() ?? 'other';

            $output = new Document([
                'framework' => \array_key_exists($name, Config::getParam('frameworks')) ? $name : 'other',
                'installCommand' => $framework?->getInstallCommand() ?? '',
                'buildCommand' => $framework?->getBuildCommand() ?? '',
                'outputDirectory' => $framework?->getOutputDirectory() ?? '',
            ]);
        } else {
            $runtime = Detection::runtime($packager, $files, $vcs->listRepositoryLanguages($owner, $repositoryName));

            if ($runtime === null) {
                throw new Exception(Exception::FUNCTION_RUNTIME_NOT_DETECTED);
            }

            $runtimeWithVersion = '';
            foreach (Config::getParam('runtimes') as $runtimeKey => $runtimeConfig) {
                if ($runtimeConfig['key'] === $runtime->getName()) {
                    $runtimeWithVersion = $runtimeKey;
                }
            }

            if (empty($runtimeWithVersion)) {
                throw new Exception(Exception::FUNCTION_RUNTIME_NOT_DETECTED);
            }

            $output = new Document([
                'runtime' => $runtimeWithVersion,
                'commands' => $runtime->getCommands(),
                'entrypoint' => $runtime->getEntrypoint(),
                'framework' => $this->detectFunctionFramework($vcs, $owner, $repositoryName, $providerRootDirectory, $files, $packager, $runtimeWithVersion),
            ]);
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

        $response->dynamic($output, $type === 'framework' ? Response::MODEL_DETECTION_FRAMEWORK : Response::MODEL_DETECTION_RUNTIME);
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

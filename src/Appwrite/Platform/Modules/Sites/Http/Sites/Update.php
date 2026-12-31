<?php

namespace Appwrite\Platform\Modules\Sites\Http\Sites;

use Appwrite\Auth\Key;
use Appwrite\Deployment\Deployments;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\Platform\Modules\Compute\Validator\Specification;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\RepositoryWebhooks;
use Appwrite\Vcs\Validator\Directory;
use Executor\Executor;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Storage\Device;
use Utopia\System\System;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Update extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'updateSite';
    }

    public function __construct()
    {
        $this->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/sites/:siteId')
            ->desc('Update site')
            ->groups(['api', 'sites'])
            ->label('scope', 'sites.write')
            ->label('resourceType', RESOURCE_TYPE_SITES)
            ->label('event', 'sites.[siteId].update')
            ->label('audits.event', 'sites.update')
            ->label('audits.resource', 'site/{response.$id}')
            ->label('usage.resource', 'site/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'sites',
                group: 'sites',
                name: 'update',
                description: <<<EOT
                Update site by its unique ID.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_SITE,
                    )
                ]
            ))
            ->param('siteId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Site ID.', false, ['dbForProject'])
            ->param('name', '', new Text(128), 'Site name. Max length: 128 chars.')
            ->param('framework', '', new WhiteList(\array_keys(Config::getParam('frameworks')), true), 'Sites framework.', enum: new Enum(name: 'Framework'))
            ->param('enabled', null, new Nullable(new Boolean()), 'Is site enabled? When set to \'disabled\', users cannot access the site but Server SDKs with and API key can still access the site. No data is lost when this is toggled.', true)
            ->param('logging', null, new Nullable(new Boolean()), 'Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, request logs will exclude logs and errors, and site responses will be slightly faster.', true)
            ->param('timeout', null, new Nullable(new Range(1, (int) System::getEnv('_APP_SITES_TIMEOUT', 30))), 'Maximum request time in seconds.', true)
            ->param('installCommand', null, new Nullable(new Text(8192, 0)), 'Install Command.', true)
            ->param('buildCommand', null, new Nullable(new Text(8192, 0)), 'Build Command.', true)
            ->param('startCommand', null, new Nullable(new Text(8192, 0)), 'Custom start command. Leave empty to use default.', true)
            ->param('outputDirectory', null, new Nullable(new Text(8192, 0)), 'Output Directory for site.', true)
            ->param('buildRuntime', '', new WhiteList(array_keys(Config::getParam('runtimes')), true), 'Runtime to use during build step.', true, enum: new Enum(name: 'BuildRuntime'))
            ->param('adapter', null, new Nullable(new WhiteList(['static', 'ssr'])), 'Framework adapter defining rendering strategy. Allowed values are: static, ssr', true, enum: new Enum(name: 'Adapter'))
            ->param('fallbackFile', null, new Nullable(new Text(255, 0)), 'Fallback file for single page application sites.', true)
            ->param('installationId', '', new Text(128, 0), 'Appwrite Installation ID for VCS (Version Control System) deployment.', true)
            ->param('providerRepositoryId', null, new Nullable(new Text(128, 0)), 'Repository ID of the repo linked to the site.', true)
            ->param('providerBranch', '', new Text(128, 0), 'Production branch for the repo linked to the site.', true)
            ->param('providerSilentMode', null, new Nullable(new Boolean()), 'Is the VCS (Version Control System) connection in silent mode for the repo linked to the site? In silent mode, no comments or checks are posted to commits and pull requests.', true)
            ->param('providerRootDirectory', '', new Directory(), 'Path to site code in the linked repo.', true)
            ->param('providerBranches', null, new Nullable(new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE)), 'List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches.', true)
            ->param('providerPaths', null, new Nullable(new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE)), 'List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes.', true)
            ->param('buildSpecification', null, fn (array $plan) => new Nullable(new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0),
                'buildSpecifications'
            )), 'Build specification for the site deployments.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('runtimeSpecification', null, fn (array $plan) => new Nullable(new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0)
            )), 'Runtime specification for the SSR executions.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('deploymentRetention', null, new Nullable(new Range(0, APP_COMPUTE_DEPLOYMENT_MAX_RETENTION)), 'Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention.', true)
            ->param('scopes', null, new Nullable(new ArrayList(new WhiteList(\array_keys(Config::getParam('projectScopes')), true), APP_LIMIT_ARRAY_SCOPES_SIZE)), 'List of scopes allowed for API key auto-generated for every site build and SSR execution. Maximum of ' . APP_LIMIT_ARRAY_SCOPES_SIZE . ' scopes are allowed.', true, enum: new Enum(name: 'ProjectKeyScopes'))
            ->param('description', null, new Nullable(new Text(1024, 0)), 'Optional description for the site.', true)
            ->param('providerComments', null, new Nullable(new Boolean()), 'Post a build summary on pull requests for the repo linked to the site. Commit statuses are still reported when disabled. Ignored in silent mode.', true)
            ->param('providerDeployments', null, new Nullable(new Boolean()), 'Deploy every push that matches the branch and path rules for the repo linked to the site. When disabled, deploy manually.', true)
            ->param('providerStatuses', null, new Nullable(new Boolean()), 'Report the build status on each commit for the repo linked to the site. Ignored in silent mode.', true)
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('publisherForBuilds')
            ->inject('dbForPlatform')
            ->inject('vcsFactory')
            ->inject('repositoryWebhooks')
            ->inject('executor')
            ->inject('authorization')
            ->inject('deployments')
            ->inject('buildTimeout')
            ->inject('bus')
            ->inject('platform')
            ->inject('apiKey')
            ->inject('deviceForBuilds')
            ->callback($this->action(...));
    }

    public function action(
        string $siteId,
        string $name,
        string $framework,
        ?bool $enabled,
        ?bool $logging,
        ?int $timeout,
        ?string $installCommand,
        ?string $buildCommand,
        ?string $startCommand,
        ?string $outputDirectory,
        string $buildRuntime,
        ?string $adapter,
        ?string $fallbackFile,
        string $installationId,
        ?string $providerRepositoryId,
        string $providerBranch,
        ?bool $providerSilentMode,
        string $providerRootDirectory,
        ?array $providerBranches,
        ?array $providerPaths,
        ?string $buildSpecification,
        ?string $runtimeSpecification,
        ?int $deploymentRetention,
        ?array $scopes,
        ?string $description,
        ?bool $providerComments,
        ?bool $providerDeployments,
        ?bool $providerStatuses,
        Request $request,
        Response $response,
        Database $dbForProject,
        Document $project,
        Event $queueForEvents,
        BuildPublisher $publisherForBuilds,
        Database $dbForPlatform,
        VcsFactory $vcsFactory,
        RepositoryWebhooks $repositoryWebhooks,
        Executor $executor,
        Authorization $authorization,
        Deployments $deployments,
        int $buildTimeout,
        Bus $bus,
        array $platform,
        ?Key $apiKey,
        ?Device $deviceForBuilds = null,
    ) {
        if (!empty($adapter)) {
            $configFramework = Config::getParam('frameworks')[$framework] ?? [];
            $adapters = \array_keys($configFramework['adapters'] ?? []);
            $validator = new WhiteList($adapters, true);
            if (!$validator->isValid($adapter)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Adapter not supported for the selected framework.');
            }
        }

        // TODO: If only branch changes, re-deploy
        $site = $dbForProject->getDocument('sites', $siteId);

        if ($site->isEmpty()) {
            throw new Exception(Exception::SITE_NOT_FOUND);
        }

        // Scopes the site already has stay; only new ones need the key to hold them
        if ($apiKey !== null && !$apiKey->mayGrant(\array_diff($scopes ?? [], $site->getAttribute('scopes', [])))) {
            throw new Exception(Exception::GENERAL_UNAUTHORIZED_SCOPE, 'An API key cannot grant scopes it does not hold.');
        }

        $installation = $dbForPlatform->getDocument('installations', $installationId);

        if (!empty($installationId) && $installation->isEmpty()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        if (!empty($providerRepositoryId) && (empty($installationId) || empty($providerBranch))) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'When connecting to VCS (Version Control System), you need to provide "installationId" and "providerBranch".');
        }

        if (empty($framework)) {
            $framework = $site->getAttribute('framework');
        }

        // Clients written before a migration resend the version it moved the site from.
        if (empty($buildRuntime) || RuntimeStages::current()->migrated($buildRuntime, $site->getAttribute('buildRuntime'), new \DateTimeImmutable())) {
            $buildRuntime = $site->getAttribute('buildRuntime');
        }

        // Clients resend the build runtime on every save, so only a switch is checked:
        // a site stays editable on a runtime that is no longer enabled or is deprecated.
        if ($buildRuntime !== $site->getAttribute('buildRuntime')) {
            $allowList = Config::getParam('runtimes-enabled')['sites'];
            if (!empty($allowList) && !\in_array($buildRuntime, $allowList, true)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Runtime "' . $buildRuntime . '" is not supported');
            }

            RuntimeStages::current()->assertSelectable($buildRuntime, new \DateTimeImmutable(), 'sites');
        }

        $description ??= $site->getAttribute('description', '');
        $buildSpecification ??= $site->getAttribute('buildSpecification', APP_SITES_BUILD_SPECIFICATION_DEFAULT);
        $runtimeSpecification ??= $site->getAttribute('runtimeSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT);
        $enabled ??= $site->getAttribute('enabled', true);
        $logging ??= $site->getAttribute('logging', true);
        $timeout ??= $site->getAttribute('timeout', 30);
        $installCommand ??= $site->getAttribute('installCommand', '');
        $buildCommand ??= $site->getAttribute('buildCommand', '');
        $startCommand ??= $site->getAttribute('startCommand', '');
        $outputDirectory ??= $site->getAttribute('outputDirectory', '');
        $fallbackFile ??= $site->getAttribute('fallbackFile', '');
        $deploymentRetention ??= $site->getAttribute('deploymentRetention', 0);

        if ($adapter === null) {
            $adapter = $site->getAttribute('adapter', '');
            // A kept adapter the new framework does not support is cleared, so the next build detects it again
            $adapters = \array_keys(Config::getParam('frameworks')[$framework]['adapters'] ?? []);
            if (!empty($adapter) && !\in_array($adapter, $adapters, true)) {
                $adapter = '';
            }
        }

        $repositoryId = $site->getAttribute('repositoryId', '');
        $repositoryInternalId = $site->getAttribute('repositoryInternalId', '');

        $isConnected = !empty($site->getAttribute('providerRepositoryId', ''));

        // Disconnecting turns silent mode on, so a new connection starts without it
        $providerSilentMode ??= !$isConnected && !empty($providerRepositoryId) ? false : $site->getAttribute('providerSilentMode', false);

        if (!empty($installationId) && $installation->getAttribute('projectId') !== $project->getId()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        // Omitted providerRepositoryId (null) on a connected site — preserve existing VCS values
        if ($isConnected && $providerRepositoryId === null) {
            $providerRepositoryId = $site->getAttribute('providerRepositoryId', '');
            $installationId = $site->getAttribute('installationId', '');
            $providerBranch = $providerBranch ?: $site->getAttribute('providerBranch', '');
            $providerRootDirectory = $providerRootDirectory ?: $site->getAttribute('providerRootDirectory', '');
            $repositoryId = $site->getAttribute('repositoryId', '');
            $repositoryInternalId = $site->getAttribute('repositoryInternalId', '');
            $installation = $dbForPlatform->getDocument('installations', $installationId);
        }

        // Git disconnect logic. Disconnecting only when providerRepositoryId is empty, allowing for continue updates without disconnecting git
        if ($isConnected && empty($providerRepositoryId)) {
            $repositories = $dbForPlatform->find('repositories', [
                Query::equal('projectInternalId', [$project->getSequence()]),
                Query::equal('resourceInternalId', [$site->getSequence()]),
                Query::equal('resourceType', ['site']),
                Query::limit(100),
            ]);

            foreach ($repositories as $repository) {
                $dbForPlatform->deleteDocument('repositories', $repository->getId());
            }

            $providerRepositoryId = '';
            $installationId = '';
            $providerBranch = '';
            $providerRootDirectory = '';
            $providerSilentMode = true;
            $repositoryId = '';
            $repositoryInternalId = '';
        }

        if (!$isConnected && !empty($providerRepositoryId)) {
            $providerAdapter = $vcsFactory->fromInstallation($installation);
            [$owner, $repositoryName] = $this->resolveInstallationRepository($providerAdapter, $installation, $providerRepositoryId);

            $teamId = $project->getAttribute('teamId', '');
            $repository = new Document([
                '$id' => Id::unique(),
                '$permissions' => $this->getPermissions($teamId, $project->getId()),
                'installationId' => $installation->getId(),
                'installationInternalId' => $installation->getSequence(),
                'projectId' => $project->getId(),
                'projectInternalId' => $project->getSequence(),
                'providerRepositoryId' => $providerRepositoryId,
                'resourceId' => $site->getId(),
                'resourceInternalId' => $site->getSequence(),
                'resourceType' => 'site',
                'providerPullRequestIds' => []
            ]);
            $repository = $dbForPlatform->createDocument('repositories', $repository);
            $repositoryId = $repository->getId();
            $repositoryInternalId = $repository->getSequence();

            try {
                $repositoryWebhooks->ensure($providerAdapter, $installation, $dbForPlatform, $providerRepositoryId, $owner, $repositoryName);
            } catch (\Throwable $error) {
                $dbForPlatform->deleteDocument('repositories', $repository->getId());
                throw $error;
            }
        }

        // Reconnecting a connected site only moves the site to the new installation, while
        // webhook deployments take theirs from the repository link
        if ($isConnected && !empty($providerRepositoryId) && !empty($repositoryId) && !$installation->isEmpty()) {
            $repository = $dbForPlatform->getDocument('repositories', $repositoryId);
            if (
                !$repository->isEmpty()
                && $repository->getAttribute('providerRepositoryId') === $providerRepositoryId
                && $repository->getAttribute('installationInternalId') !== $installation->getSequence()
            ) {
                $this->resolveInstallationRepository($vcsFactory->fromInstallation($installation), $installation, $providerRepositoryId);

                $dbForPlatform->updateDocument('repositories', $repository->getId(), new Document([
                    'installationId' => $installation->getId(),
                    'installationInternalId' => $installation->getSequence(),
                ]));
            }
        }

        $live = true;

        if (
            $site->getAttribute('name') !== $name ||
            $site->getAttribute('buildCommand') !== $buildCommand ||
            $site->getAttribute('installCommand') !== $installCommand ||
            $site->getAttribute('startCommand') !== $startCommand ||
            $site->getAttribute('outputDirectory') !== $outputDirectory ||
            $site->getAttribute('providerRootDirectory') !== $providerRootDirectory ||
            $site->getAttribute('framework') !== $framework ||
            $site->getAttribute('buildRuntime') !== $buildRuntime
        ) {
            $live = false;
        }

        // Enforce Cold Start if spec limits or logging change; a runtime is built for its logging mode.
        if (!empty($site->getAttribute('deploymentId'))) {
            $specsChanged = false;
            if ($site->getAttribute('runtimeSpecification', '') !== $runtimeSpecification) {
                $specsChanged = true;
            } elseif ($site->getAttribute('buildSpecification', '') !== $buildSpecification) {
                $specsChanged = true;
            } elseif ($site->getAttribute('logging', true) !== $logging) {
                $specsChanged = true;
            }

            if ($specsChanged) {
                try {
                    $executor->deleteRuntime($project->getId(), $site->getAttribute('deploymentId'));
                } catch (\Throwable $th) {
                    // Don't throw if the deployment doesn't exist
                    if ($th->getCode() !== 404) {
                        throw $th;
                    }
                }
            }
        }

        $previous = $site;
        $site = $dbForProject->updateDocument('sites', $site->getId(), new Document(array_merge($site->getArrayCopy(), [
            'name' => $name,
            'description' => $description,
            'framework' => $framework,
            'enabled' => $enabled,
            'logging' => $logging,
            'live' => $live,
            'timeout' => $timeout,
            'deploymentRetention' => $deploymentRetention,
            'installCommand' => $installCommand,
            'buildCommand' => $buildCommand,
            'startCommand' => $startCommand,
            'outputDirectory' => $outputDirectory,
            'installationId' => $installation->getId(),
            'installationInternalId' => $installation->getSequence(),
            'providerRepositoryId' => $providerRepositoryId,
            'repositoryId' => $repositoryId,
            'repositoryInternalId' => $repositoryInternalId,
            'providerBranch' => $providerBranch,
            'providerRootDirectory' => $providerRootDirectory,
            'providerSilentMode' => $providerSilentMode,
            'providerComments' => $providerComments ?? $site->getAttribute('providerComments', true),
            'providerDeployments' => $providerDeployments ?? $site->getAttribute('providerDeployments', true),
            'providerStatuses' => $providerStatuses ?? $site->getAttribute('providerStatuses', true),
            'providerBranches' => $providerBranches ?? $site->getAttribute('providerBranches', []),
            'providerPaths' => $providerPaths ?? $site->getAttribute('providerPaths', []),
            'buildSpecification' => $buildSpecification,
            'runtimeSpecification' => $runtimeSpecification,
            'search' => implode(' ', [$siteId, $name, $description, $framework]),
            'buildRuntime' => $buildRuntime,
            'adapter' => $adapter,
            'fallbackFile' => $fallbackFile,
            'scopes' => $scopes ?? $site->getAttribute('scopes', []),
        ])));

        $this->deleteStaleBuildCache($deviceForBuilds, $project->getId(), $previous, $site);

        // Redeploy logic
        if (!$isConnected && !empty($providerRepositoryId)) {
            $this->redeployVcsSite($request, $site, $project, $installation, $dbForProject, $dbForPlatform, $publisherForBuilds, new Document(), $vcsFactory->fromInstallation($installation), true, $authorization, $deployments, $buildTimeout, $bus, $platform);
        }

        $queueForEvents->setParam('siteId', $site->getId());

        $response->dynamic($site, Response::MODEL_SITE);
    }
}

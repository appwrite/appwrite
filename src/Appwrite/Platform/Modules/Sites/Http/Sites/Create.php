<?php

namespace Appwrite\Platform\Modules\Sites\Http\Sites;

use Appwrite\Auth\Key;
use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\Platform\Modules\Compute\Validator\Specification;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\RepositoryWebhooks;
use Appwrite\Vcs\Validator\Directory;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createSite';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/sites')
            ->desc('Create site')
            ->groups(['api', 'sites'])
            ->label('scope', 'sites.write')
            ->label('resourceType', RESOURCE_TYPE_SITES)
            ->label('event', 'sites.[siteId].create')
            ->label('audits.event', 'site.create')
            ->label('audits.resource', 'site/{response.$id}')
            ->label('usage.resource', 'site/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'sites',
                group: 'sites',
                name: 'create',
                description: <<<EOT
                Create a new site.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_SITE,
                    )
                ],
            ))
            ->param('siteId', '', fn (Database $dbForProject) => new CustomId(false, $dbForProject->getMaxUidLength()), 'Site ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.', false, ['dbForProject'])
            ->param('name', '', new Text(128), 'Site name. Max length: 128 chars.')
            ->param('framework', '', new WhiteList(\array_keys(Config::getParam('frameworks')), true), 'Sites framework.', enum: new Enum(name: 'Framework'))
            ->param('enabled', true, new Boolean(), 'Is site enabled? When set to \'disabled\', users cannot access the site but Server SDKs with and API key can still access the site. No data is lost when this is toggled.', true)
            ->param('logging', true, new Boolean(), 'Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, request logs will exclude logs and errors, and site responses will be slightly faster.', true)
            ->param('timeout', 30, new Range(1, (int) System::getEnv('_APP_SITES_TIMEOUT', 30)), 'Maximum request time in seconds.', true)
            ->param('installCommand', '', new Text(8192, 0), 'Install Command.', true)
            ->param('buildCommand', '', new Text(8192, 0), 'Build Command.', true)
            ->param('startCommand', '', new Text(8192, 0), 'Custom start command. Leave empty to use default.', true)
            ->param('outputDirectory', '', new Text(8192, 0), 'Output Directory for site.', true)
            ->param('buildRuntime', '', new WhiteList(array_keys(Config::getParam('runtimes')), true), 'Runtime to use during build step.', enum: new Enum(name: 'BuildRuntime'))
            ->param('adapter', '', new WhiteList(['static', 'ssr']), 'Framework adapter defining rendering strategy. Allowed values are: static, ssr', true, enum: new Enum(name: 'Adapter'))
            ->param('installationId', '', new Text(128, 0), 'Appwrite Installation ID for VCS (Version Control System) deployment.', true)
            ->param('fallbackFile', '', new Text(255, 0), 'Fallback file for single page application sites.', true)
            ->param('providerRepositoryId', '', new Text(128, 0), 'Repository ID of the repo linked to the site.', true)
            ->param('providerBranch', '', new Text(128, 0), 'Production branch for the repo linked to the site.', true)
            ->param('providerSilentMode', false, new Boolean(), 'Is the VCS (Version Control System) connection in silent mode for the repo linked to the site? In silent mode, no comments or checks are posted to commits and pull requests.', true)
            ->param('providerRootDirectory', '', new Directory(), 'Path to site code in the linked repo.', true)
            ->param('providerBranches', [], new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE), 'List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches.', true)
            ->param('providerPaths', [], new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE), 'List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes.', true)
            ->param('buildSpecification', fn (array $plan) => $this->getDefaultSpecification($plan, 'buildSpecifications', APP_SITES_BUILD_SPECIFICATION_DEFAULT, true), fn (array $plan) => new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0),
                'buildSpecifications'
            ), 'Build specification for the site deployments.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('runtimeSpecification', fn (array $plan) => $this->getDefaultSpecification($plan), fn (array $plan) => new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0)
            ), 'Runtime specification for the SSR executions.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('deploymentRetention', 0, new Range(0, APP_COMPUTE_DEPLOYMENT_MAX_RETENTION), 'Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention.', true)
            ->param('scopes', [], new ArrayList(new WhiteList(\array_keys(Config::getParam('projectScopes')), true), APP_LIMIT_ARRAY_SCOPES_SIZE), 'List of scopes allowed for API key auto-generated for every site build and SSR execution. Maximum of ' . APP_LIMIT_ARRAY_SCOPES_SIZE . ' scopes are allowed.', true, enum: new Enum(name: 'ProjectKeyScopes'))
            ->param('description', '', new Text(1024, 0), 'Optional description for the site.', true)
            ->param('providerComments', true, new Boolean(), 'Post a build summary on pull requests for the repo linked to the site. Commit statuses are still reported when disabled. Ignored in silent mode.', true)
            ->param('providerDeployments', true, new Boolean(), 'Deploy every push that matches the branch and path rules for the repo linked to the site. When disabled, deploy manually.', true)
            ->param('providerStatuses', true, new Boolean(), 'Report the build status on each commit for the repo linked to the site. Ignored in silent mode.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('dbForPlatform')
            ->inject('vcsFactory')
            ->inject('repositoryWebhooks')
            ->inject('apiKey')
            ->callback($this->action(...));
    }

    public function action(
        string $siteId,
        string $name,
        string $framework,
        bool $enabled,
        bool $logging,
        int $timeout,
        string $installCommand,
        string $buildCommand,
        string $startCommand,
        string $outputDirectory,
        string $buildRuntime,
        string $adapter,
        string $installationId,
        string $fallbackFile,
        string $providerRepositoryId,
        string $providerBranch,
        bool $providerSilentMode,
        string $providerRootDirectory,
        array $providerBranches,
        array $providerPaths,
        string $buildSpecification,
        string $runtimeSpecification,
        int $deploymentRetention,
        array $scopes,
        string $description,
        bool $providerComments,
        bool $providerDeployments,
        bool $providerStatuses,
        Response $response,
        Database $dbForProject,
        Document $project,
        Event $queueForEvents,
        Database $dbForPlatform,
        VcsFactory $vcsFactory,
        RepositoryWebhooks $repositoryWebhooks,
        ?Key $apiKey,
    ) {
        if ($apiKey !== null && !$apiKey->mayGrant($scopes)) {
            throw new Exception(Exception::GENERAL_UNAUTHORIZED_SCOPE, 'An API key cannot grant scopes it does not hold.');
        }

        if (!empty($adapter)) {
            $configFramework = Config::getParam('frameworks')[$framework] ?? [];
            $adapters = \array_keys($configFramework['adapters'] ?? []);
            $validator = new WhiteList($adapters, true);
            if (!$validator->isValid($adapter)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Adapter not supported for the selected framework.');
            }
        }

        $allowList = \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_SITES_RUNTIMES', ''))));

        if (!empty($allowList) && !empty($buildRuntime) && !\in_array($buildRuntime, $allowList, true)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Runtime "' . $buildRuntime . '" is not supported');
        }

        RuntimeStages::current()->assertSelectable($buildRuntime, new \DateTimeImmutable(), 'sites');

        $siteId = ($siteId == 'unique()') ? Id::unique() : $siteId;

        $installation = $dbForPlatform->getDocument('installations', $installationId);

        if (!empty($installationId) && $installation->isEmpty()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        if (!empty($installationId) && $installation->getAttribute('projectId') !== $project->getId()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        if (!empty($providerRepositoryId) && (empty($installationId) || empty($providerBranch))) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'When connecting to VCS (Version Control System), you need to provide "installationId" and "providerBranch".');
        }

        if (!empty($providerRepositoryId)) {
            $providerAdapter = $vcsFactory->fromInstallation($installation);
            [$owner, $repositoryName] = $this->resolveInstallationRepository($providerAdapter, $installation, $providerRepositoryId);
        }

        $site = new Document([
            '$id' => $siteId,
            'enabled' => $enabled,
            'live' => true,
            'logging' => $logging,
            'name' => $name,
            'description' => $description,
            'framework' => $framework,
            'deploymentRetention' => $deploymentRetention,
            'deploymentInternalId' => '',
            'deploymentId' => '',
            'timeout' => $timeout,
            'installCommand' => $installCommand,
            'buildCommand' => $buildCommand,
            'startCommand' => $startCommand,
            'outputDirectory' => $outputDirectory,
            'search' => implode(' ', [$siteId, $name, $description, $framework]),
            'fallbackFile' => $fallbackFile,
            'installationId' => $installation->getId(),
            'installationInternalId' => $installation->getSequence(),
            'providerRepositoryId' => $providerRepositoryId,
            'repositoryId' => '',
            'repositoryInternalId' => '',
            'providerBranch' => $providerBranch,
            'providerRootDirectory' => $providerRootDirectory,
            'providerSilentMode' => $providerSilentMode,
            'providerComments' => $providerComments,
            'providerDeployments' => $providerDeployments,
            'providerStatuses' => $providerStatuses,
            'providerBranches' => $providerBranches,
            'providerPaths' => $providerPaths,
            'buildSpecification' => $buildSpecification,
            'runtimeSpecification' => $runtimeSpecification,
            'buildRuntime' => $buildRuntime,
            'adapter' => $adapter,
            'scopes' => $scopes,
        ]);

        try {
            $site = $dbForProject->createDocument('sites', $site);
        } catch (DuplicateException) {
            throw new Exception(Exception::SITE_ALREADY_EXISTS);
        }

        if (!empty($providerRepositoryId)) {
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

            try {
                $repositoryWebhooks->ensure($providerAdapter, $installation, $dbForPlatform, $providerRepositoryId, $owner, $repositoryName);
            } catch (\Throwable $error) {
                // Don't leave an orphaned repositories document behind -- it
                // would make the next retry's connection count look like a
                // repeat, silently skipping webhook creation.
                $dbForPlatform->deleteDocument('repositories', $repository->getId());
                throw $error;
            }

            $site->setAttribute('repositoryId', $repository->getId());
            $site->setAttribute('repositoryInternalId', $repository->getSequence());

            $site = $dbForProject->updateDocument('sites', $site->getId(), new Document([
                'repositoryId' => $repository->getId(),
                'repositoryInternalId' => $repository->getSequence(),
            ]));
        }

        $queueForEvents->setParam('siteId', $site->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($site, Response::MODEL_SITE);
    }
}

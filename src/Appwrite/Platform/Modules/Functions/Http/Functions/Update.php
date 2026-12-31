<?php

namespace Appwrite\Platform\Modules\Functions\Http\Functions;

use Appwrite\Auth\Key;
use Appwrite\Deployment\Deployments;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Event\Validator\FunctionEvent;
use Appwrite\Extend\Exception;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\Platform\Modules\Compute\Validator\Specification;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Task\Validator\Cron;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\RepositoryWebhooks;
use Appwrite\Vcs\Validator\Directory;
use Executor\Executor;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Roles;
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
        return 'updateFunction';
    }

    public function __construct()
    {
        $this->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/functions/:functionId')
            ->desc('Update function')
            ->groups(['api', 'functions'])
            ->label('scope', 'functions.write')
            ->label('event', 'functions.[functionId].update')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('audits.event', 'function.update')
            ->label('audits.resource', 'function/{response.$id}')
            ->label('usage.resource', 'function/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'functions',
                name: 'update',
                description: <<<EOT
                Update function by its unique ID.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_FUNCTION,
                    )
                ]
            ))
            ->param('functionId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Function ID.', false, ['dbForProject'])
            ->param('name', '', new Text(128), 'Function name. Max length: 128 chars.')
            ->param('runtime', '', new WhiteList(array_keys(Config::getParam('runtimes')), true), 'Execution runtime.', true, enum: new Enum(name: 'Runtime'))
            ->param('execute', null, new Nullable(new Roles(APP_LIMIT_ARRAY_PARAMS_SIZE)), 'An array of role strings with execution permissions. By default no user is granted with any execute permissions. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' roles are allowed, each 64 characters long.', true)
            ->param('events', null, new Nullable(new ArrayList(new FunctionEvent(), APP_LIMIT_ARRAY_PARAMS_SIZE)), 'Events list. Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' events are allowed.', true)
            ->param('schedule', null, new Nullable(new Cron()), 'Schedule CRON syntax. Cannot be combined with interval.', true)
            ->param('timeout', null, new Nullable(new Range(1, (int) System::getEnv('_APP_FUNCTIONS_TIMEOUT', 900))), 'Maximum execution time in seconds.', true)
            ->param('enabled', null, new Nullable(new Boolean()), 'Is function enabled? When set to \'disabled\', users cannot access the function but Server SDKs with and API key can still access the function. No data is lost when this is toggled.', true)
            ->param('logging', null, new Nullable(new Boolean()), 'Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, executions will exclude logs and errors, and will be slightly faster.', true)
            ->param('entrypoint', null, new Nullable(new Text(1028, 0)), 'Entrypoint File. This path is relative to the "providerRootDirectory".', true)
            ->param('commands', null, new Nullable(new Text(8192, 0)), 'Build Commands.', true)
            ->param('scopes', null, new Nullable(new ArrayList(new WhiteList(array_keys(Config::getParam('projectScopes')), true), APP_LIMIT_ARRAY_SCOPES_SIZE)), 'List of scopes allowed for API Key auto-generated for every execution. Maximum of ' . APP_LIMIT_ARRAY_SCOPES_SIZE . ' scopes are allowed.', true, enum: new Enum(name: 'ProjectKeyScopes'))
            ->param('installationId', '', new Text(128, 0), 'Appwrite Installation ID for VCS (Version Controle System) deployment.', true)
            ->param('providerRepositoryId', null, new Nullable(new Text(128, 0)), 'Repository ID of the repo linked to the function', true)
            ->param('providerBranch', '', new Text(128, 0), 'Production branch for the repo linked to the function', true)
            ->param('providerSilentMode', null, new Nullable(new Boolean()), 'Is the VCS (Version Control System) connection in silent mode for the repo linked to the function? In silent mode, no comments or checks are posted to commits and pull requests.', true)
            ->param('providerRootDirectory', '', new Directory(), 'Path to function code in the linked repo.', true)
            ->param('providerBranches', null, new Nullable(new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE)), 'List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches.', true)
            ->param('providerPaths', null, new Nullable(new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE)), 'List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes.', true)
            ->param('buildSpecification', null, fn (array $plan) => new Nullable(new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0),
                'buildSpecifications'
            )), 'Build specification for the function deployments.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('runtimeSpecification', null, fn (array $plan) => new Nullable(new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0)
            )), 'Runtime specification for the function executions.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('deploymentRetention', null, new Nullable(new Range(0, APP_COMPUTE_DEPLOYMENT_MAX_RETENTION)), 'Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention.', true)
            ->param('interval', null, new Nullable(new Range(0, Database::MAX_INT)), 'Minutes between scheduled executions. Appwrite picks when within each interval the function runs. Use 0 to disable. Cannot be combined with schedule. When omitted, the current interval is kept unless schedule is set.', true)
            ->param('description', null, new Nullable(new Text(1024, 0)), 'Optional description for the function.', true)
            ->param('providerComments', null, new Nullable(new Boolean()), 'Post a build summary on pull requests for the repo linked to the function. Commit statuses are still reported when disabled. Ignored in silent mode.', true)
            ->param('providerDeployments', null, new Nullable(new Boolean()), 'Deploy every push that matches the branch and path rules for the repo linked to the function. When disabled, deploy manually.', true)
            ->param('providerStatuses', null, new Nullable(new Boolean()), 'Report the build status on each commit for the repo linked to the function. Ignored in silent mode.', true)
            ->param('framework', null, new Nullable(new WhiteList(['', ...\array_keys(Config::getParam('functionFrameworks'))], true)), 'Web framework the function runs, such as `express`. The function\'s code is then an app of that framework, listening on the `PORT` environment variable. Set to an empty string for a function written for the Appwrite runtime.', true)
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('publisherForBuilds')
            ->inject('deployments')
            ->inject('buildTimeout')
            ->inject('dbForPlatform')
            ->inject('vcsFactory')
            ->inject('repositoryWebhooks')
            ->inject('executor')
            ->inject('authorization')
            ->inject('platform')
            ->inject('apiKey')
            ->inject('deviceForBuilds')
            ->callback($this->action(...));
    }

    public function action(
        string $functionId,
        string $name,
        string $runtime,
        ?array $execute,
        ?array $events,
        ?string $schedule,
        ?int $timeout,
        ?bool $enabled,
        ?bool $logging,
        ?string $entrypoint,
        ?string $commands,
        ?array $scopes,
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
        ?int $interval,
        ?string $description,
        ?bool $providerComments,
        ?bool $providerDeployments,
        ?bool $providerStatuses,
        ?string $framework,
        Request $request,
        Response $response,
        Database $dbForProject,
        Document $project,
        Event $queueForEvents,
        BuildPublisher $publisherForBuilds,
        Deployments $deployments,
        int $buildTimeout,
        Database $dbForPlatform,
        VcsFactory $vcsFactory,
        RepositoryWebhooks $repositoryWebhooks,
        Executor $executor,
        Authorization $authorization,
        array $platform,
        ?Key $apiKey,
        ?Device $deviceForBuilds = null,
    ) {
        // TODO: If only branch changes, re-deploy
        $function = $dbForProject->getDocument('functions', $functionId);

        if ($function->isEmpty()) {
            throw new Exception(Exception::FUNCTION_NOT_FOUND);
        }

        $scopes ??= $function->getAttribute('scopes', []);

        // Scopes the function already has stay; only new ones need the key to hold them
        if ($apiKey !== null && !$apiKey->mayGrant(\array_diff($scopes, $function->getAttribute('scopes', [])))) {
            throw new Exception(Exception::GENERAL_UNAUTHORIZED_SCOPE, 'An API key cannot grant scopes it does not hold.');
        }

        $installation = $dbForPlatform->getDocument('installations', $installationId);

        if (!empty($installationId) && $installation->isEmpty()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        if (!empty($providerRepositoryId) && (empty($installationId) || empty($providerBranch))) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'When connecting to VCS (Version Control System), you need to provide "installationId" and "providerBranch".');
        }

        if (!empty($schedule) && !empty($interval)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Set either "schedule" or "interval", not both.');
        }

        // Clients that predate interval omit it, so keep the stored one unless a cron replaces it.
        $interval ??= empty($schedule) ? $function->getAttribute('interval', 0) : 0;
        $schedule ??= $interval === 0 ? $function->getAttribute('schedule', '') : '';

        // Clients written before a migration resend the version it moved the function from.
        if (empty($runtime) || RuntimeStages::current()->migrated($runtime, $function->getAttribute('runtime'), new \DateTimeImmutable())) {
            $runtime = $function->getAttribute('runtime');
        }

        // Clients resend the runtime on every save, so only a switch is checked:
        // a function stays editable on a runtime that is no longer enabled or is deprecated.
        if ($runtime !== $function->getAttribute('runtime')) {
            $allowList = Config::getParam('runtimes-enabled')['functions'];
            if (!empty($allowList) && !\in_array($runtime, $allowList, true)) {
                throw new Exception(Exception::FUNCTION_RUNTIME_UNSUPPORTED, 'Runtime "' . $runtime . '" is not supported');
            }

            RuntimeStages::current()->assertSelectable($runtime, new \DateTimeImmutable(), 'functions');
        }

        $execute ??= $function->getAttribute('execute', []);
        $events ??= $function->getAttribute('events', []);
        $timeout ??= $function->getAttribute('timeout', 15);
        $enabled ??= $function->getAttribute('enabled', true);
        $logging ??= $function->getAttribute('logging', true);
        $entrypoint ??= $function->getAttribute('entrypoint', '');
        $commands ??= $function->getAttribute('commands', '');
        if ($framework === null) {
            $framework = $function->getAttribute('framework', '');
            // A framework since removed from the config must not block other updates.
            if (!isset(Config::getParam('functionFrameworks')[$framework])) {
                $framework = '';
            }
        }

        if ($framework !== '') {
            $configFramework = Config::getParam('functionFrameworks')[$framework] ?? null;
            if ($configFramework === null) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Framework "' . $framework . '" is not supported.');
            }
            if (!\in_array($runtime, $configFramework['runtimes'], true)) {
                throw new Exception(Exception::FUNCTION_RUNTIME_UNSUPPORTED, $configFramework['name'] . ' does not support runtime "' . $runtime . '".');
            }

            // Like create: a function switched to a framework without its own
            // entrypoint or build command gets the framework's.
            $entrypoint = $entrypoint !== '' ? $entrypoint : $configFramework['entrypoint'];
            $commands = $commands !== '' ? $commands : $configFramework['installCommand'];
        }

        $deploymentRetention ??= $function->getAttribute('deploymentRetention', 0);
        $description ??= $function->getAttribute('description', '');
        $buildSpecification ??= $function->getAttribute('buildSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT);
        $runtimeSpecification ??= $function->getAttribute('runtimeSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT);

        $repositoryId = $function->getAttribute('repositoryId', '');
        $repositoryInternalId = $function->getAttribute('repositoryInternalId', '');

        $isConnected = !empty($function->getAttribute('providerRepositoryId', ''));

        // Disconnecting turns silent mode on, so a new connection starts without it
        $providerSilentMode ??= !$isConnected && !empty($providerRepositoryId) ? false : $function->getAttribute('providerSilentMode', false);

        if (!empty($installationId) && $installation->getAttribute('projectId') !== $project->getId()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        // Omitted providerRepositoryId (null) on a connected function — preserve existing VCS values
        if ($isConnected && $providerRepositoryId === null) {
            $providerRepositoryId = $function->getAttribute('providerRepositoryId', '');
            $installationId = $function->getAttribute('installationId', '');
            $providerBranch = $providerBranch ?: $function->getAttribute('providerBranch', '');
            $providerRootDirectory = $providerRootDirectory ?: $function->getAttribute('providerRootDirectory', '');
            $repositoryId = $function->getAttribute('repositoryId', '');
            $repositoryInternalId = $function->getAttribute('repositoryInternalId', '');
            $installation = $dbForPlatform->getDocument('installations', $installationId);
        }

        // Git disconnect logic. Disconnecting only when providerRepositoryId is empty, allowing for continue updates without disconnecting git
        if ($isConnected && empty($providerRepositoryId)) {
            $repositories = $dbForPlatform->find('repositories', [
                Query::equal('projectInternalId', [$project->getSequence()]),
                Query::equal('resourceInternalId', [$function->getSequence()]),
                Query::equal('resourceType', ['function']),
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

        // Git connect logic
        if (!$isConnected && !empty($providerRepositoryId)) {
            $providerAdapter = $vcsFactory->fromInstallation($installation);
            [$owner, $repositoryName] = $this->resolveInstallationRepository($providerAdapter, $installation, $providerRepositoryId);

            $teamId = $project->getAttribute('teamId', '');

            $repository = $dbForPlatform->createDocument('repositories', new Document([
                '$id' => Id::unique(),
                '$permissions' => $this->getPermissions($teamId, $project->getId()),
                'installationId' => $installation->getId(),
                'installationInternalId' => $installation->getSequence(),
                'projectId' => $project->getId(),
                'projectInternalId' => $project->getSequence(),
                'providerRepositoryId' => $providerRepositoryId,
                'resourceId' => $function->getId(),
                'resourceInternalId' => $function->getSequence(),
                'resourceType' => 'function',
                'providerPullRequestIds' => [],
            ]));

            $repositoryId = $repository->getId();
            $repositoryInternalId = $repository->getSequence();

            try {
                $repositoryWebhooks->ensure($providerAdapter, $installation, $dbForPlatform, $providerRepositoryId, $owner, $repositoryName);
            } catch (\Throwable $error) {
                $dbForPlatform->deleteDocument('repositories', $repository->getId());
                throw $error;
            }
        }

        // Reconnecting a connected function only moves the function to the new installation, while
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
            $function->getAttribute('name') !== $name ||
            $function->getAttribute('entrypoint') !== $entrypoint ||
            $function->getAttribute('commands') !== $commands ||
            $function->getAttribute('framework', '') !== $framework ||
            $function->getAttribute('providerRootDirectory') !== $providerRootDirectory ||
            $function->getAttribute('runtime') !== $runtime
        ) {
            $live = false;
        }

        // Enforce Cold Start if spec limits or logging change. The executor
        // builds a runtime for its logging mode: only a logged runtime mounts
        // the logs volume, and an unlogged one can run in a user namespace.
        if (!empty($function->getAttribute('deploymentId'))) {
            $specsChanged = false;
            if ($function->getAttribute('runtimeSpecification', '') !== $runtimeSpecification) {
                $specsChanged = true;
            } elseif ($function->getAttribute('buildSpecification', '') !== $buildSpecification) {
                $specsChanged = true;
            } elseif ($function->getAttribute('logging', true) !== $logging) {
                $specsChanged = true;
            }

            if ($specsChanged) {
                try {
                    $executor->deleteRuntime($project->getId(), $function->getAttribute('deploymentId'));
                } catch (\Throwable $th) {
                    // Don't throw if the deployment doesn't exist
                    if ($th->getCode() !== 404) {
                        throw $th;
                    }
                }
            }
        }

        $previous = $function;
        $function = $dbForProject->updateDocument('functions', $function->getId(), new Document(array_merge($function->getArrayCopy(), [
            'execute' => $execute,
            'name' => $name,
            'description' => $description,
            'runtime' => $runtime,
            'events' => $events,
            'schedule' => $schedule,
            'interval' => $interval,
            'timeout' => $timeout,
            'enabled' => $enabled,
            'live' => $live,
            'logging' => $logging,
            'entrypoint' => $entrypoint,
            'commands' => $commands,
            'framework' => $framework,
            'scopes' => $scopes,
            'deploymentRetention' => $deploymentRetention,
            'installationId' => $installation->getId(),
            'installationInternalId' => $installation->getSequence(),
            'providerRepositoryId' => $providerRepositoryId,
            'repositoryId' => $repositoryId,
            'repositoryInternalId' => $repositoryInternalId,
            'providerBranch' => $providerBranch,
            'providerRootDirectory' => $providerRootDirectory,
            'providerSilentMode' => $providerSilentMode,
            'providerComments' => $providerComments ?? $function->getAttribute('providerComments', true),
            'providerDeployments' => $providerDeployments ?? $function->getAttribute('providerDeployments', true),
            'providerStatuses' => $providerStatuses ?? $function->getAttribute('providerStatuses', true),
            'providerBranches' => $providerBranches ?? $function->getAttribute('providerBranches', []),
            'providerPaths' => $providerPaths ?? $function->getAttribute('providerPaths', []),
            'buildSpecification' => $buildSpecification,
            'runtimeSpecification' => $runtimeSpecification,
            'search' => implode(' ', [$functionId, $name, $description, $runtime]),
        ])));

        $this->deleteStaleBuildCache($deviceForBuilds, $project->getId(), $previous, $function);

        // Redeploy logic
        if (!$isConnected && !empty($providerRepositoryId)) {
            $this->redeployVcsFunction($request, $function, $project, $installation, $dbForProject, $publisherForBuilds, new Document(), $vcsFactory->fromInstallation($installation), true, $deployments, $buildTimeout, $platform);
        }

        // Inform scheduler if function is still active
        $schedule = $authorization->skip(fn () => $dbForPlatform->getDocument('schedules', $function->getAttribute('scheduleId')));

        // Re-create schedule if missing
        if ($schedule->isEmpty()) {
            $schedule = $authorization->skip(
                fn () => $dbForPlatform->createDocument('schedules', new Document([
                    'region' => $project->getAttribute('region'),
                    'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION,
                    'resourceId' => $function->getId(),
                    'resourceInternalId' => $function->getSequence(),
                    'resourceUpdatedAt' => DateTime::now(),
                    'projectId' => $project->getId(),
                    'projectInternalId' => $project->getSequence(),
                    'schedule'  => $function->getAttribute('schedule'),
                    'interval' => $function->getAttribute('interval', 0),
                    'active' => false,
                ]))
            );

            $function = $dbForProject->updateDocument('functions', $function->getId(), new Document([
                'scheduleId' => $schedule->getId(),
                'scheduleInternalId' => $schedule->getSequence(),
            ]));
        }

        $schedule
            ->setAttribute('projectInternalId', $project->getSequence())
            ->setAttribute('resourceUpdatedAt', DateTime::now())
            ->setAttribute('schedule', $function->getAttribute('schedule'))
            ->setAttribute('interval', $function->getAttribute('interval', 0))
            ->setAttribute('active', (!empty($function->getAttribute('schedule')) || !empty($function->getAttribute('interval'))) && !empty($function->getAttribute('deploymentId')));
        $authorization->skip(fn () => $dbForPlatform->updateDocument('schedules', $schedule->getId(), $schedule));

        $queueForEvents->setParam('functionId', $function->getId());

        $response->dynamic($function, Response::MODEL_FUNCTION);
    }
}

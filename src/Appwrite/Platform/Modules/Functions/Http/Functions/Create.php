<?php

namespace Appwrite\Platform\Modules\Functions\Http\Functions;

use Appwrite\Auth\Key;
use Appwrite\Bus\Events\RuleCreated;
use Appwrite\Certificates\Certificates;
use Appwrite\Deployment\Deployments;
use Appwrite\Event\Certificate as CertificateEvent;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Certificate as CertificateMessage;
use Appwrite\Event\Message\Func as FunctionMessage;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Event\Publisher\Certificate;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Realtime;
use Appwrite\Event\Validator\FunctionEvent;
use Appwrite\Event\Webhook;
use Appwrite\Extend\Exception;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\Platform\Modules\Compute\Validator\Specification;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Task\Validator\Cron;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model\Rule;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\RepositoryWebhooks;
use Appwrite\Vcs\Validator\Directory;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Roles;
use Utopia\Http\Request;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;
use Utopia\VCS\Adapter\Git;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createFunction';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/functions')
            ->desc('Create function')
            ->groups(['api', 'functions'])
            ->label('scope', 'functions.write')
            ->label('event', 'functions.[functionId].create')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('audits.event', 'function.create')
            ->label('audits.resource', 'function/{response.$id}')
            ->label('usage.resource', 'function/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'functions',
                name: 'create',
                description: <<<EOT
                Create a new function. You can pass a list of [permissions](https://appwrite.io/docs/permissions) to allow different project users or team with access to execute the function using the client API.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_FUNCTION,
                    )
                ],
            ))
            ->param('functionId', '', fn (Database $dbForProject) => new CustomId(false, $dbForProject->getMaxUidLength()), 'Function ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.', false, ['dbForProject'])
            ->param('name', '', new Text(128), 'Function name. Max length: 128 chars.')
            ->param('runtime', '', new WhiteList(array_keys(Config::getParam('runtimes')), true), 'Execution runtime.', enum: new Enum(name: 'Runtime'))
            ->param('execute', [], new Roles(APP_LIMIT_ARRAY_PARAMS_SIZE), 'An array of role strings with execution permissions. By default no user is granted with any execute permissions. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' roles are allowed, each 64 characters long.', true)
            ->param('events', [], new ArrayList(new FunctionEvent(), APP_LIMIT_ARRAY_PARAMS_SIZE), 'Events list. Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' events are allowed.', true)
            ->param('schedule', '', new Cron(), 'Schedule CRON syntax. Cannot be combined with interval.', true)
            ->param('timeout', 15, new Range(1, (int) System::getEnv('_APP_FUNCTIONS_TIMEOUT', 900)), 'Function maximum execution time in seconds.', true)
            ->param('enabled', true, new Boolean(), 'Is function enabled? When set to \'disabled\', users cannot access the function but Server SDKs with and API key can still access the function. No data is lost when this is toggled.', true)
            ->param('logging', false, new Boolean(), 'Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, executions will exclude logs and errors, and will be slightly faster. Disabled by default.', true)
            ->param('entrypoint', '', new Text(1028, 0), 'Entrypoint File. This path is relative to the "providerRootDirectory".', true)
            ->param('commands', '', new Text(8192, 0), 'Build Commands.', true)
            ->param('scopes', [], new ArrayList(new WhiteList(array_keys(Config::getParam('projectScopes')), true), APP_LIMIT_ARRAY_SCOPES_SIZE), 'List of scopes allowed for API key auto-generated for every execution. Maximum of ' . APP_LIMIT_ARRAY_SCOPES_SIZE . ' scopes are allowed.', true, enum: new Enum(name: 'ProjectKeyScopes'))
            ->param('installationId', '', new Text(128, 0), 'Appwrite Installation ID for VCS (Version Control System) deployment.', true)
            ->param('providerRepositoryId', '', new Text(128, 0), 'Repository ID of the repo linked to the function.', true)
            ->param('providerBranch', '', new Text(128, 0), 'Production branch for the repo linked to the function.', true)
            ->param('providerSilentMode', false, new Boolean(), 'Is the VCS (Version Control System) connection in silent mode for the repo linked to the function? In silent mode, no comments or checks are posted to commits and pull requests.', true)
            ->param('providerRootDirectory', '', new Directory(), 'Path to function code in the linked repo.', true)
            ->param('providerBranches', [], new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE), 'List of branch name patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all branches.', true)
            ->param('providerPaths', [], new ArrayList(new Text(128), APP_LIMIT_ARRAY_PARAMS_SIZE), 'List of file path patterns to trigger automatic deployments. Supports wildcards. Leave empty to deploy on all file changes.', true)
            ->param('buildSpecification', fn (array $plan) => $this->getDefaultSpecification($plan, 'buildSpecifications'), fn (array $plan) => new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0),
                'buildSpecifications'
            ), 'Build specification for the function deployments.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('runtimeSpecification', fn (array $plan) => $this->getDefaultSpecification($plan), fn (array $plan) => new Specification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0)
            ), 'Runtime specification for the function executions.', true, ['plan'], example: 's-1vcpu-512mb')
            ->param('templateRepository', '', new Text(128, 0), 'Repository name of the template.', true, deprecated: true)
            ->param('templateOwner', '', new Text(128, 0), 'The name of the owner of the template.', true, deprecated: true)
            ->param('templateRootDirectory', '', new Directory(), 'Path to function code in the template repo.', true, deprecated: true)
            ->param('templateVersion', '', new Text(128, 0), 'Version (tag) for the repo linked to the function template.', true, deprecated: true)
            ->param('deploymentRetention', 0, new Range(0, APP_COMPUTE_DEPLOYMENT_MAX_RETENTION), 'Days to keep non-active deployments before deletion. Value 0 keeps all deployments unless the server applies a default retention.', true)
            ->param('interval', 0, new Range(0, Database::MAX_INT), 'Minutes between scheduled executions. Appwrite picks when within each interval the function runs. Use 0 to disable. Cannot be combined with schedule.', true)
            ->param('description', '', new Text(1024, 0), 'Optional description for the function.', true)
            ->param('providerComments', true, new Boolean(), 'Post a build summary on pull requests for the repo linked to the function. Commit statuses are still reported when disabled. Ignored in silent mode.', true)
            ->param('providerDeployments', true, new Boolean(), 'Deploy every push that matches the branch and path rules for the repo linked to the function. When disabled, deploy manually.', true)
            ->param('providerStatuses', true, new Boolean(), 'Report the build status on each commit for the repo linked to the function. Ignored in silent mode.', true)
            ->param('framework', '', new WhiteList(['', ...\array_keys(Config::getParam('functionFrameworks'))], true), 'Web framework the function runs, such as `express`. The function\'s code is then an app of that framework, listening on the `PORT` environment variable. Leave empty for a function written for the Appwrite runtime.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('timelimit')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('publisherForBuilds')
            ->inject('deployments')
            ->inject('buildTimeout')
            ->inject('queueForRealtime')
            ->inject('queueForWebhooks')
            ->inject('publisherForFunctions')
            ->inject('dbForPlatform')
            ->inject('publisherForCertificates')
            ->inject('certificateIssuer')
            ->inject('request')
            ->inject('vcsFactory')
            ->inject('repositoryWebhooks')
            ->inject('authorization')
            ->inject('bus')
            ->inject('platform')
            ->inject('apiKey')
            ->callback($this->action(...));
    }

    public function action(
        string $functionId,
        string $name,
        string $runtime,
        array $execute,
        array $events,
        ?string $schedule,
        int $timeout,
        bool $enabled,
        bool $logging,
        string $entrypoint,
        string $commands,
        array $scopes,
        string $installationId,
        string $providerRepositoryId,
        string $providerBranch,
        bool $providerSilentMode,
        string $providerRootDirectory,
        array $providerBranches,
        array $providerPaths,
        string $buildSpecification,
        string $runtimeSpecification,
        string $templateRepository,
        string $templateOwner,
        string $templateRootDirectory,
        string $templateVersion,
        int $deploymentRetention,
        int $interval,
        string $description,
        bool $providerComments,
        bool $providerDeployments,
        bool $providerStatuses,
        string $framework,
        Response $response,
        Database $dbForProject,
        callable $timelimit,
        Document $project,
        Event $queueForEvents,
        BuildPublisher $publisherForBuilds,
        Deployments $deployments,
        int $buildTimeout,
        Realtime $queueForRealtime,
        Webhook $queueForWebhooks,
        FunctionPublisher $publisherForFunctions,
        Database $dbForPlatform,
        Certificate $publisherForCertificates,
        Certificates $certificateIssuer,
        Request $request,
        VcsFactory $vcsFactory,
        RepositoryWebhooks $repositoryWebhooks,
        Authorization $authorization,
        Bus $bus,
        array $platform,
        ?Key $apiKey,
    ) {
        if ($apiKey !== null && !$apiKey->mayGrant($scopes)) {
            throw new Exception(Exception::GENERAL_UNAUTHORIZED_SCOPE, 'An API key cannot grant scopes it does not hold.');
        }

        $schedule ??= '';

        if ($schedule !== '' && $interval !== 0) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Set either "schedule" or "interval", not both.');
        }

        // Temporary abuse check
        $abuseCheck = function () use ($project, $timelimit, $response): void {
            $abuseKey = 'projectId:{projectId},url:{url}';
            $abuseLimit = System::getEnv('_APP_FUNCTIONS_CREATION_ABUSE_LIMIT', 50);
            $abuseTime = 86400; // 1 day

            $isRateLimited = $timelimit($abuseKey, $abuseLimit, $abuseTime, function (TimeLimit $timeLimit) use ($project, $response): bool {
                $timeLimit = $timeLimit->withParams([
                    '{projectId}' => (string) $project->getId(),
                    '{url}' => '/v1/functions',
                ]);

                $enabled = System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') !== 'disabled';
                $result = $enabled ? $timeLimit->check() : $timeLimit->peek();

                $response
                    ->addHeader('X-RateLimit-Limit', (string) $result->limit)
                    ->addHeader('X-RateLimit-Remaining', (string) $result->remaining)
                    ->addHeader('X-RateLimit-Reset', (string) $result->reset);

                return $enabled && $result->limited;
            });

            if ($isRateLimited) {
                throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED);
            }
        };

        $abuseCheck();

        $functionId = ($functionId == 'unique()') ? Id::unique() : $functionId;

        $allowList = Config::getParam('runtimes-enabled')['functions'];

        if (!empty($allowList) && !\in_array($runtime, $allowList)) {
            throw new Exception(Exception::FUNCTION_RUNTIME_UNSUPPORTED, 'Runtime "' . $runtime . '" is not supported');
        }

        RuntimeStages::current()->assertSelectable($runtime, new \DateTimeImmutable(), 'functions');

        if ($framework !== '') {
            $configFramework = Config::getParam('functionFrameworks')[$framework];
            if (!\in_array($runtime, $configFramework['runtimes'], true)) {
                throw new Exception(Exception::FUNCTION_RUNTIME_UNSUPPORTED, $configFramework['name'] . ' does not support runtime "' . $runtime . '".');
            }

            $entrypoint = $entrypoint !== '' ? $entrypoint : $configFramework['entrypoint'];
            $commands = $commands !== '' ? $commands : $configFramework['installCommand'];
        }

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

        try {
            $function = $dbForProject->createDocument('functions', new Document([
                '$id' => $functionId,
                'execute' => $execute,
                'enabled' => $enabled,
                'live' => true,
                'logging' => $logging,
                'name' => $name,
                'description' => $description,
                'runtime' => $runtime,
                'deploymentRetention' => $deploymentRetention,
                'deploymentInternalId' => '',
                'deploymentId' => '',
                'events' => $events,
                'schedule' => $schedule,
                'interval' => $interval,
                'scheduleInternalId' => '',
                'scheduleId' => '',
                'timeout' => $timeout,
                'entrypoint' => $entrypoint,
                'commands' => $commands,
                'framework' => $framework,
                'scopes' => $scopes,
                'startCommand' => '',
                'search' => implode(' ', [$functionId, $name, $description, $runtime]),
                'version' => 'v5',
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
            ]));
        } catch (DuplicateException) {
            throw new Exception(Exception::FUNCTION_ALREADY_EXISTS);
        }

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

        $function->setAttribute('scheduleId', $schedule->getId());
        $function->setAttribute('scheduleInternalId', $schedule->getSequence());

        // Git connect logic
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
                'resourceId' => $function->getId(),
                'resourceInternalId' => $function->getSequence(),
                'resourceType' => 'function',
                'providerPullRequestIds' => []
            ]);

            try {
                $repository = $repositoryWebhooks->link($providerAdapter, $installation, $dbForPlatform, $repository, $owner, $repositoryName);
            } catch (\Throwable $error) {
                // Left behind, the function would look connected and refuse the same request when it is tried again
                $authorization->skip(fn () => $dbForPlatform->deleteDocuments('schedules', [Query::equal('$sequence', [$schedule->getSequence()])]));
                $dbForProject->deleteDocuments('functions', [Query::equal('$sequence', [$function->getSequence()])]);
                throw $error;
            }

            $function->setAttribute('repositoryId', $repository->getId());
            $function->setAttribute('repositoryInternalId', $repository->getSequence());
        }

        $function = $dbForProject->updateDocument('functions', $function->getId(), new Document([
            'scheduleId' => $function->getAttribute('scheduleId'),
            'scheduleInternalId' => $function->getAttribute('scheduleInternalId'),
            'repositoryId' => $function->getAttribute('repositoryId'),
            'repositoryInternalId' => $function->getAttribute('repositoryInternalId'),
        ]));

        // Backwards compatibility with 1.6 behaviour
        $requestFormat = $request->getHeaderLine('x-appwrite-response-format', System::getEnv('_APP_SYSTEM_RESPONSE_FORMAT', ''));
        if ($requestFormat && version_compare($requestFormat, '1.7.0', '<')) {
            // build from template
            $template = new Document([]);
            if (
                !empty($templateRepository)
                && !empty($templateOwner)
                && !empty($templateRootDirectory)
                && !empty($templateVersion)
            ) {
                $template->setAttribute('repositoryName', $templateRepository)
                    ->setAttribute('ownerName', $templateOwner)
                    ->setAttribute('rootDirectory', $templateRootDirectory)
                    ->setAttribute('version', $templateVersion);
            }

            if (!empty($providerRepositoryId)) {
                // Deploy VCS
                $template = new Document();

                $installation = $dbForPlatform->getDocument('installations', $function->getAttribute('installationId'));
                $deployment = $this->redeployVcsFunction(
                    request: $request,
                    function: $function,
                    project: $project,
                    installation: $installation,
                    dbForProject: $dbForProject,
                    publisherForBuilds: $publisherForBuilds,
                    deployments: $deployments,
                    template: $template,
                    vcs: $vcsFactory->fromInstallation($installation),
                    activate: true,
                    platform: $platform,
                    reference: $providerBranch,
                    referenceType: 'branch',
                    buildTimeout: $buildTimeout
                );

            } elseif (!$template->isEmpty()) {
                // Deploy non-VCS from the template's public GitHub repository.
                $templateVersion = Base::resolveTemplateRef($vcsFactory, $templateOwner, $templateRepository, Git::CLONE_TYPE_TAG, $templateVersion);

                $deployment = $deployments->createFromRef(
                    $function,
                    new Document([
                        '$id' => Id::unique(),
                        'entrypoint' => $function->getAttribute('entrypoint', ''),
                        'buildCommands' => $function->getAttribute('commands', ''),
                        'startCommand' => $function->getAttribute('startCommand', ''),
                        'providerRepositoryName' => $templateRepository,
                        'providerRepositoryOwner' => $templateOwner,
                        'providerRepositoryUrl' => "https://github.com/{$templateOwner}/{$templateRepository}",
                        'providerBranchUrl' => "https://github.com/{$templateOwner}/{$templateRepository}/blob/{$templateVersion}",
                        // The coordinates a redeploy needs: remote-source builds
                        // never store a tarball.
                        'providerBranch' => $templateVersion,
                        'providerRootDirectory' => $templateRootDirectory,
                        'type' => 'vcs',
                        'activate' => true,
                    ]),
                    $buildTimeout,
                    $templateOwner,
                    $templateRepository,
                    Git::CLONE_TYPE_TAG,
                    $templateVersion,
                    $templateRootDirectory,
                );
            }

            $functionsDomain = $platform['functionsDomain'];
            if (!empty($functionsDomain) && isset($deployment) && !$deployment->isEmpty()) {
                $routeSubdomain = Id::unique();
                $domain = "{$routeSubdomain}.{$functionsDomain}";
                // TODO: (@Meldiron) Remove after 1.7.x migration
                $isMd5 = System::getEnv('_APP_RULES_FORMAT') === 'md5';
                $ruleId = $isMd5 ? md5($domain) : Id::unique();

                $rule = $authorization->skip(
                    fn () => $dbForPlatform->createDocument('rules', new Document([
                        '$id' => $ruleId,
                        'projectId' => $project->getId(),
                        'projectInternalId' => $project->getSequence(),
                        'domain' => $domain,
                        'status' => 'verified',
                        'type' => 'deployment',
                        'trigger' => 'manual',
                        'deploymentId' => $deployment->getId(),
                        'deploymentInternalId' => $deployment->getSequence(),
                        'deploymentResourceType' => 'function',
                        'deploymentResourceId' => $function->getId(),
                        'deploymentResourceInternalId' => $function->getSequence(),
                        'deploymentVcsProviderBranch' => '',
                        'certificateId' => '',
                        'search' => implode(' ', [$ruleId, $domain]),
                        'owner' => 'Appwrite',
                        'region' => $project->getAttribute('region')
                    ]))
                );
                $bus->dispatch(new RuleCreated($rule->getArrayCopy()));

                $ruleCreate =
                    $queueForEvents
                        ->setProject($project)
                        ->setEvent('rules.[ruleId].create')
                        ->setParam('ruleId', $rule->getId())
                        ->setPayload((new Rule())->payload($rule));

                /** Trigger Webhook */
                $queueForWebhooks
                    ->from($ruleCreate)
                    ->trigger();

                /** Trigger Functions */
                $publisherForFunctions->enqueue(FunctionMessage::fromEvent(
                    event: $ruleCreate->getEvent(),
                    params: $ruleCreate->getParams(),
                    project: $ruleCreate->getProject(),
                    user: $ruleCreate->getUser(),
                    userId: $ruleCreate->getUserId(),
                    payload: $ruleCreate->getPayload(),
                    platform: $ruleCreate->getPlatform(),
                ));

                /** Trigger Realtime Events */
                $queueForRealtime
                    ->setSubscribers(['console', $project->getId()])
                    ->from($ruleCreate)
                    ->trigger();

                if ($certificateIssuer->isAutoIssueEnabled(new Document([
                    'domain' => $domain,
                    'owner' => 'Appwrite',
                ]))) {
                    $publisherForCertificates->enqueue(new CertificateMessage(
                        project: $project,
                        domain: new Document([
                            'domain' => $domain,
                            'domainType' => 'function',
                        ]),
                        action: CertificateEvent::ACTION_GENERATION,
                    ));
                }
            }
        }

        $queueForEvents->setParam('functionId', $function->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($function, Response::MODEL_FUNCTION);
    }
}

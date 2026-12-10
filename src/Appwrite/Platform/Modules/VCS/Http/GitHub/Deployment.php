<?php

namespace Appwrite\Platform\Modules\VCS\Http\GitHub;

use Appwrite\Bus\Events\RuleCreated;
use Appwrite\Deployment\GitAction;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Compute\Base as ComputeBase;
use Appwrite\Vcs\Comment;
use Appwrite\Vcs\DeliveredCommit;
use Appwrite\Vcs\RepositoryPullRequestCleanup;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\DSN\DSN;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Validator\Contains;
use Utopia\Validator\Globstar;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\OwnerNotFound;
use Utopia\VCS\Exception\RepositoryNotFound;

trait Deployment
{
    protected function createGitDeployments(
        Git $vcs,
        string $providerInstallationId,
        array $repositories,
        string $providerBranch,
        string $providerBranchUrl,
        string $providerRepositoryName,
        string $providerRepositoryUrl,
        string $providerRepositoryOwner,
        string $providerCommitHash,
        string $providerCommitAuthor,
        string $providerCommitAuthorUrl,
        string $providerCommitMessage,
        string $providerCommitUrl,
        string $providerPullRequestId,
        array $providerAffectedFiles,
        bool $external,
        Database $dbForPlatform,
        Authorization $authorization,
        Bus $bus,
        callable $getProjectDB,
        array $platform,
        callable $deploymentsFactory,
    ) {
        $errors = [];
        $heads = [];
        $deliveredCommit = new DeliveredCommit($vcs);
        $provider = $vcs->getName();
        foreach ($repositories as $repository) {
            $logBase = "vcs.{$provider}.event.repo.unknown";

            try {
                $repositoryId = $repository->getId();
                $projectId = $repository->getAttribute('projectId');
                $resourceId = $repository->getAttribute('resourceId');
                $resourceType = $repository->getAttribute('resourceType');

                $logBase = "vcs.{$provider}.event.repo.{$repositoryId}";
                Span::add('project.id', $projectId);
                Span::add("{$logBase}.resource.id", $resourceId);
                Span::add("{$logBase}.resource.type", $resourceType);

                if ($resourceType !== "function" && $resourceType !== "site") {
                    continue;
                }

                $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $projectId));

                if ($project->isEmpty()) {
                    throw new Exception(Exception::PROJECT_NOT_FOUND, 'Repository references non-existent project');
                }

                $timeout = $this->beforeCreateGitDeployment($project, $repository, $dbForPlatform, $authorization)
                    ?? (int) System::getEnv('_APP_COMPUTE_BUILD_TIMEOUT', 900);

                try {
                    $dsn = new DSN($project->getAttribute('database'));
                    $databaseName = $dsn->getHost();
                } catch (\InvalidArgumentException) {
                    $databaseName = $project->getAttribute('database');
                }

                $databases = Config::getParam('pools-database', []);
                $index = in_array($databaseName, $databases);

                if ($index === false) {
                    Console::error("Database: '{$databaseName}' is not part of region: " . System::getEnv('_APP_REGION'));
                    continue;
                }

                $dbForProject = $getProjectDB($project);
                $resourceCollection = $resourceType === "function" ? 'functions' : 'sites';
                $resource = $authorization->skip(fn () => $dbForProject->getDocument($resourceCollection, $resourceId));
                if ($resource->isEmpty()) {
                    Span::add("{$logBase}.build.skipped.reason", 'resource not found');
                    Span::add("{$logBase}.build.skipped", 'true');
                    continue;
                }

                // Stale repository rows can outlive a disconnect, so only build for the repository the resource still links to.
                if ($resource->getAttribute('repositoryId', '') !== $repositoryId) {
                    Span::add("{$logBase}.build.skipped.reason", 'repository not connected');
                    Span::add("{$logBase}.build.skipped", 'true');
                    continue;
                }
                $resourceInternalId = $resource->getSequence();

                if ($resource->getAttribute('providerDeployments', true) === false) {
                    Span::add("{$logBase}.build.skipped.reason", 'auto deploy off');
                    Span::add("{$logBase}.build.skipped", 'true');
                    continue;
                }

                $validator = new Contains(VCS_DEPLOYMENT_SKIP_PATTERNS);
                if ($validator->isValid($providerCommitMessage)) {
                    Span::add("{$logBase}.build.skipped.reason", $validator->getDescription());
                    Span::add("{$logBase}.build.skipped", 'true');
                    $this->reportSkip($vcs, $providerInstallationId, $repository, $project, $resource, $dbForProject, $authorization, $deliveredCommit, $providerCommitHash, $providerBranch, $providerPullRequestId, 'message', 'the commit message asks to skip deployments');
                    continue;
                }

                // Skip deployments when the branch or affected files do not match configured build triggers.
                $branchTrigger = new Globstar($resource->getAttribute('providerBranches', []));
                if (!$branchTrigger->isValid($providerBranch)) {
                    Span::add("{$logBase}.build.skipped.reason", 'branch');
                    Span::add("{$logBase}.build.skipped", 'true');
                    $this->reportSkip($vcs, $providerInstallationId, $repository, $project, $resource, $dbForProject, $authorization, $deliveredCommit, $providerCommitHash, $providerBranch, $providerPullRequestId, 'branch', "branch '{$providerBranch}' does not match the deployment branches");
                    continue;
                }

                $providerPaths = $resource->getAttribute('providerPaths', []);
                if (!empty($providerPaths) && !empty($providerAffectedFiles)) {
                    $pathTrigger = new Globstar($providerPaths);
                    $pathMatched = false;
                    foreach ($providerAffectedFiles as $file) {
                        if ($pathTrigger->isValid($file)) {
                            $pathMatched = true;
                            break;
                        }
                    }

                    if (!$pathMatched) {
                        Span::add("{$logBase}.build.skipped.reason", 'path');
                        Span::add("{$logBase}.build.skipped", 'true');
                        $this->reportSkip($vcs, $providerInstallationId, $repository, $project, $resource, $dbForProject, $authorization, $deliveredCommit, $providerCommitHash, $providerBranch, $providerPullRequestId, 'path', 'no changed file matches the deployment paths');
                        continue;
                    }
                }

                $deploymentId = Id::unique();
                $repositoryId = $repository->getId();
                $repositoryInternalId = $repository->getSequence();
                $providerRepositoryId = $repository->getAttribute('providerRepositoryId');
                $installationId = $repository->getAttribute('installationId');
                $installationInternalId = $repository->getAttribute('installationInternalId');
                $productionBranch = $resource->getAttribute('providerBranch');
                $activate = false;

                if ($providerBranch == $productionBranch && $external === false) {
                    $activate = true;
                }

                $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);
                try {
                    $repositoryName = $vcs->getRepositoryName($providerRepositoryId);
                } catch (RepositoryNotFound $e) {
                    throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
                }

                // A provider without an installation-scoped webhook authenticates every delivery
                // with the one instance-wide secret Appwrite registers on each connected
                // repository, so the body speaks for no particular repository: anyone holding it
                // could name this repository, its production branch and any commit in it. The
                // branch and the commit are only trusted once the provider itself reports the
                // commit as that branch's head, which a forged delivery cannot choose.
                if (empty($providerPullRequestId) && !\in_array(Git::WEBHOOK_SCOPE_INSTALLATION, $vcs->getSupportedWebhookScopes(), true)) {
                    $key = "{$owner}/{$repositoryName}/{$providerBranch}";

                    if (!\array_key_exists($key, $heads)) {
                        try {
                            $heads[$key] = $vcs->getLatestCommit($owner, $repositoryName, $providerBranch)['commitHash'] ?? '';
                        } catch (RepositoryNotFound) {
                            $heads[$key] = null;
                        }
                    }

                    $head = $heads[$key];

                    if ($head === null) {
                        Span::add("{$logBase}.build.skipped.reason", 'branch not found');
                        Span::add("{$logBase}.build.skipped", 'true');
                        Console::warning("Skipping repository '{$repositoryId}': branch '{$providerBranch}' was not found");
                        continue;
                    }

                    if (empty($providerCommitHash) || $providerCommitHash !== $head) {
                        Span::add("{$logBase}.build.skipped.reason", 'commit is not the branch head');
                        Span::add("{$logBase}.build.skipped", 'true');
                        Console::warning("Skipping repository '{$repositoryId}': pushed commit '{$providerCommitHash}' is not the head of branch '{$providerBranch}'");
                        continue;
                    }
                }

                // A pull-request delivery from such a provider is held to the same rule: it
                // comments on the pull request it names and, for an external one, reports a check
                // on the commit it names, both with this installation's credential. They are only
                // trusted once the provider reports that pull request in this repository with that
                // commit at the head of that branch, so a forged delivery can neither pick another
                // pull request nor mark an arbitrary commit as waiting for authorization.
                // Compared with '' rather than empty(): '0' names a pull request too, one no provider has.
                if ($providerPullRequestId !== '' && !$deliveredCommit->isInstallationScoped()) {
                    try {
                        $trusted = $deliveredCommit->isTrusted($owner, $repositoryName, $providerBranch, $providerPullRequestId, $providerCommitHash);
                    } catch (\Throwable $e) {
                        // An unreachable or failing provider is retried: the error reaches the
                        // webhook response so the provider redelivers. Only a pull request it
                        // reports missing or unreadable refuses the delivery.
                        if (DeliveredCommit::isTransient($e)) {
                            throw $e;
                        }
                        Console::warning("Failed to read pull request '{$providerPullRequestId}' of '{$owner}/{$repositoryName}': " . $e->getMessage());
                        $trusted = false;
                    }

                    if (!$trusted) {
                        Span::add("{$logBase}.build.skipped.reason", 'commit is not the pull request head');
                        Span::add("{$logBase}.build.skipped", 'true');
                        Console::warning("Skipping repository '{$repositoryId}': commit '{$providerCommitHash}' on branch '{$providerBranch}' is not the head of pull request '{$providerPullRequestId}'");
                        continue;
                    }

                    // Whether the pull request comes from a fork is the provider's word too: a
                    // forged delivery could otherwise hold a same-repository pull request for
                    // authorization and block its merge, or pass a fork off as internal. When the
                    // provider does not say (a deleted head repository), it is treated as a fork.
                    $external = $deliveredCommit->isExternal($owner, $repositoryName, $providerPullRequestId) ?? true;
                }

                $isAuthorized = !$external;

                if (!$isAuthorized && !empty($providerPullRequestId)) {
                    if (\in_array($providerPullRequestId, $repository->getAttribute('providerPullRequestIds', []))) {
                        $isAuthorized = true;
                    }
                }

                Span::add("{$logBase}.authorized", $isAuthorized);

                $consoleUrl = $platform['consoleUrl'] ?? '';

                $authorizeUrl = $consoleUrl . "/git/authorize-contributor?projectId={$projectId}&installationId={$installationId}&repositoryId={$repositoryId}&providerPullRequestId={$providerPullRequestId}";

                $action = $isAuthorized ? ['type' => 'logs'] : ['type' => 'authorize', 'url' => $authorizeUrl];

                $commentStatus = 'waiting';
                $commentPreviewUrl = '';

                // If this action was triggered by pull request, use most up to date details in comment
                if (!empty($providerPullRequestId)) {
                    $existingDeployment = $authorization->skip(fn () => $dbForProject->findOne('deployments', [
                        Query::equal('resourceInternalId', [$resource->getSequence()]),
                        Query::equal('resourceType', [$resourceCollection]),
                        Query::equal('providerCommitHash', [$providerCommitHash]),
                        Query::equal('providerBranch', [$providerBranch]),
                        Query::orderDesc('$createdAt')
                    ]));

                    $commentStatus = $existingDeployment->getAttribute('status', 'waiting');

                    // This pass deploys nothing, so the comment links the deployment the
                    // push made; without one, it links none
                    $deploymentId = $existingDeployment->getId();

                    if ($resource->getCollection() === 'sites' && !$existingDeployment->isEmpty()) {
                        $previewRule = $authorization->skip(fn () => $dbForPlatform->findOne('rules', [
                            Query::equal('projectInternalId', [$project->getSequence()]),
                            Query::equal('type', ['deployment']), // Not redirect
                            Query::equal('trigger', ['deployment']), // Preview - Not manual
                            Query::equal('deploymentResourceType', ['site']), // Not function
                            Query::equal('deploymentInternalId', [$existingDeployment->getSequence()]),
                        ]));

                        $commentPreviewUrl = GitAction::previewUrl($previewRule);
                    }
                }

                $latestCommentId = '';
                $comments = $resource->getAttribute('providerSilentMode', false) === false && $resource->getAttribute('providerComments', true) !== false;

                if ($comments && !empty($providerPullRequestId)) {
                    $latestComment = $authorization->skip(fn () => $dbForPlatform->findOne('vcsComments', [
                        Query::equal('providerRepositoryId', [$providerRepositoryId]),
                        Query::equal('providerPullRequestId', [$providerPullRequestId]),
                        Query::orderDesc('$createdAt'),
                    ]));

                    if (!$latestComment->isEmpty()) {
                        $latestCommentId = $latestComment->getAttribute('providerCommentId', '');

                        $retries = 0;
                        $lockAcquired = false;

                        while ($retries < 9) {
                            $retries++;

                            try {
                                $dbForPlatform->createDocument('vcsCommentLocks', new Document([
                                    '$id' => $latestCommentId
                                ]));
                                $lockAcquired = true;
                                break;
                            } catch (\Throwable $err) {
                                if ($retries >= 9) {
                                    Console::warning("Error creating vcs comment lock for " . $latestCommentId . ": " . $err->getMessage());
                                }

                                \sleep(1);
                            }
                        }

                        if ($lockAcquired) {
                            // Wrap in try/finally to ensure lock file gets deleted
                            try {
                                $comment = new Comment($platform, $vcs->supportsCommentImages());
                                $comment->parseComment($vcs->getComment($owner, $repositoryName, $latestCommentId));
                                $comment->addBuild($project, $resource, $resourceType, $commentStatus, $deploymentId, $action, $commentPreviewUrl, $providerCommitHash);

                                $latestCommentId = \strval($vcs->updateComment($owner, $repositoryName, $latestCommentId, $comment->generateComment()));
                            } catch (\Throwable $e) {
                                Console::warning("Failed to update PR comment '{$latestCommentId}': " . $e->getMessage());
                            } finally {
                                $authorization->skip(fn () => $dbForPlatform->deleteDocument('vcsCommentLocks', $latestCommentId));
                            }
                        }
                    } else {
                        $comment = new Comment($platform, $vcs->supportsCommentImages());
                        $comment->addBuild($project, $resource, $resourceType, $commentStatus, $deploymentId, $action, $commentPreviewUrl, $providerCommitHash);
                        $latestCommentId = \strval($vcs->createComment($owner, $repositoryName, $providerPullRequestId, $comment->generateComment()));

                        if (!empty($latestCommentId)) {
                            $teamId = $project->getAttribute('teamId', '');

                            $latestComment = $authorization->skip(fn () => $dbForPlatform->createDocument('vcsComments', new Document([
                                '$id' => Id::unique(),
                                '$permissions' => [
                                    Permission::read(Role::team(Id::custom($teamId))),
                                    Permission::update(Role::team(Id::custom($teamId), 'owner')),
                                    Permission::update(Role::team(Id::custom($teamId), 'developer')),
                                    Permission::delete(Role::team(Id::custom($teamId), 'owner')),
                                    Permission::delete(Role::team(Id::custom($teamId), 'developer')),
                                ],
                                'installationInternalId' => $installationInternalId,
                                'installationId' => $installationId,
                                'projectInternalId' => $project->getSequence(),
                                'projectId' => $project->getId(),
                                'providerRepositoryId' => $providerRepositoryId,
                                'providerBranch' => $providerBranch,
                                'providerPullRequestId' => $providerPullRequestId,
                                'providerCommentId' => $latestCommentId
                            ])));
                        }
                    }
                } elseif ($comments && !empty($providerBranch)) {
                    $latestComments = $authorization->skip(fn () => $dbForPlatform->find('vcsComments', [
                        Query::equal('providerRepositoryId', [$providerRepositoryId]),
                        Query::equal('providerBranch', [$providerBranch]),
                        Query::orderDesc('$createdAt'),
                    ]));

                    foreach ($latestComments as $comment) {
                        $latestCommentId = $comment->getAttribute('providerCommentId', '');

                        $retries = 0;
                        $lockAcquired = false;

                        while ($retries < 9) {
                            $retries++;

                            try {
                                $dbForPlatform->createDocument('vcsCommentLocks', new Document([
                                    '$id' => $latestCommentId
                                ]));
                                $lockAcquired = true;
                                break;
                            } catch (\Throwable $err) {
                                if ($retries >= 9) {
                                    Console::warning("Error creating vcs comment lock for " . $latestCommentId . ": " . $err->getMessage());
                                }

                                \sleep(1);
                            }
                        }

                        if ($lockAcquired) {
                            // Wrap in try/finally to ensure lock file gets deleted
                            try {
                                $comment = new Comment($platform, $vcs->supportsCommentImages());
                                $comment->parseComment($vcs->getComment($owner, $repositoryName, $latestCommentId));
                                $comment->addBuild($project, $resource, $resourceType, $commentStatus, $deploymentId, $action, '', $providerCommitHash);

                                $latestCommentId = \strval($vcs->updateComment($owner, $repositoryName, $latestCommentId, $comment->generateComment()));
                            } catch (\Throwable $e) {
                                Console::warning("Failed to update PR comment '{$latestCommentId}': " . $e->getMessage());
                            } finally {
                                $authorization->skip(fn () => $dbForPlatform->deleteDocument('vcsCommentLocks', $latestCommentId));
                            }
                        }
                    }
                }

                if (!$isAuthorized) {
                    if ($resource->getAttribute('providerSilentMode', false) === true || $resource->getAttribute('providerStatuses', true) === false) {
                        continue;
                    }

                    $message = 'Authorization required for external contributor.';

                    $providerRepositoryId = $repository->getAttribute('providerRepositoryId');
                    try {
                        $repositoryName = $vcs->getRepositoryName($providerRepositoryId);
                    } catch (RepositoryNotFound $e) {
                        throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
                    }
                    $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);
                    // Keyed like the build's check, so the build takes it over once authorized
                    try {
                        $vcs->updateCheck(
                            $owner,
                            $repositoryName,
                            $providerCommitHash,
                            'action_required',
                            $resource->getAttribute('name'),
                            $message,
                            "Authorize the build: {$authorizeUrl}",
                            $authorizeUrl,
                            suite: $project->getAttribute('name'),
                            key: "{$project->getId()}/{$resource->getCollection()}/{$resource->getId()}",
                            suiteKey: $project->getId(),
                        );
                    } catch (\Throwable $e) {
                        Console::warning("Failed to report authorization required for '{$resource->getId()}': " . $e->getMessage());
                    }
                    continue;
                }

                if (!empty($providerPullRequestId)) {
                    // Update comment ID so running build can update comment
                    if (!empty($latestCommentId)) {
                        $authorization->skip(fn () => $dbForProject->updateDocuments('deployments', new Document([
                            'providerCommentId' => \strval($latestCommentId)
                        ]), [
                            Query::equal('resourceInternalId', [$resource->getSequence()]),
                            Query::equal('resourceType', [$resourceCollection]),
                            Query::equal('providerCommitHash', [$providerCommitHash]),
                            Query::equal('providerBranch', [$providerBranch]),
                        ]));
                    }

                    // A build that moved on while the comment was written reported before it
                    // could find the comment, so the comment takes the state it is in now
                    if (!$existingDeployment->isEmpty() && !empty($latestCommentId)) {
                        $linkedDeployment = $authorization->skip(fn () => $dbForProject->getDocument('deployments', $existingDeployment->getId()));
                        $linkedStatus = $linkedDeployment->getAttribute('status', $commentStatus);
                        if ($linkedStatus !== $commentStatus) {
                            try {
                                $authorization->skip(fn () => GitAction::run($linkedStatus, $vcs, $providerCommitHash, $owner, $repositoryName, $project, $resource, $linkedDeployment, $dbForPlatform, $platform));
                            } catch (\Throwable $e) {
                                Console::warning("Failed to update PR comment '{$latestCommentId}': " . $e->getMessage());
                            }
                        }
                    }

                    // Skip rest - prevent double deployments (previous one was made by push)
                    continue;
                }

                $commands = [];
                if (!empty($resource->getAttribute('installCommand', ''))) {
                    $commands[] = $resource->getAttribute('installCommand', '');
                }
                if (!empty($resource->getAttribute('buildCommand', ''))) {
                    $commands[] = $resource->getAttribute('buildCommand', '');
                }
                if (!empty($resource->getAttribute('commands', ''))) {
                    $commands[] = $resource->getAttribute('commands', '');
                }

                $deployment = new Document([
                    '$id' => $deploymentId,
                    'resourceId' => $resourceId,
                    'resourceInternalId' => $resourceInternalId,
                    'resourceType' => $resourceCollection,
                    'entrypoint' => $resource->getAttribute('entrypoint', ''),
                    'buildCommands' => \implode(' && ', $commands),
                    'startCommand' => $resource->getAttribute('startCommand', ''),
                    'buildOutput' => $resource->getAttribute('outputDirectory', ''),
                    'adapter' => $resource->getAttribute('adapter', ''),
                    'fallbackFile' => $resource->getAttribute('fallbackFile', ''),
                    'type' => 'vcs',
                    'installationId' => $installationId,
                    'installationInternalId' => $installationInternalId,
                    'providerRepositoryId' => $providerRepositoryId,
                    'repositoryId' => $repositoryId,
                    'repositoryInternalId' => $repositoryInternalId,
                    'providerBranchUrl' => $providerBranchUrl,
                    // Owner and name are resolved from the installation and the stored repository, not the
                    // delivery body: on providers with an instance-wide webhook secret a forged push must not
                    // redirect a tenant's build to a repository the sender controls.
                    'providerRepositoryName' => $repositoryName,
                    'providerRepositoryOwner' => $owner,
                    'providerRepositoryUrl' => $providerRepositoryUrl,
                    'providerCommitHash' => $providerCommitHash,
                    'providerCommitAuthorUrl' => $providerCommitAuthorUrl,
                    'providerCommitAuthor' => $providerCommitAuthor,
                    'providerCommitMessage' => mb_strimwidth($providerCommitMessage, 0, 255, '...'),
                    'providerCommitUrl' => $providerCommitUrl,
                    'providerCommentId' => \strval($latestCommentId),
                    'providerBranch' => $providerBranch,
                    'activate' => $activate,
                ]);

                // The Deployments service is built per repository: a webhook fans out to
                // many tenant projects, each with its own database.
                try {
                    $deployment = $authorization->skip(fn () => $deploymentsFactory($dbForProject, $project)
                        ->createFromVcs(
                            $resource,
                            $deployment,
                            $timeout,
                            $vcs,
                            $owner,
                            $repositoryName,
                            $providerCommitHash,
                            $resource->getAttribute('providerRootDirectory', ''),
                        ));
                } catch (\Throwable $error) {
                    // Deployments::submit() fails a deployment it refuses or cannot queue.
                    // No build will report on it, so report the failure here, or the commit
                    // status and the PR comment above stay waiting on a build that never runs.
                    $failed = $authorization->skip(fn () => $dbForProject->getDocument('deployments', $deploymentId));
                    if ($failed->getAttribute('status') === 'failed') {
                        try {
                            $authorization->skip(fn () => GitAction::run('failed', $vcs, $providerCommitHash, $owner, $repositoryName, $project, $resource, $failed, $dbForPlatform, $platform));
                        } catch (\Throwable $report) {
                            Console::warning("Failed to report deployment '{$deploymentId}' as failed: " . $report->getMessage());
                        }
                    }

                    throw $error;
                }

                if ($resource->getCollection() === 'sites') {
                    $projectId = $project->getId();

                    // Deployment preview
                    $sitesDomain = $platform['sitesDomain'];
                    $domain = Id::unique() . "." . $sitesDomain;
                    $ruleId = md5($domain);
                    $previewRuleId = $ruleId;
                    $rule = $authorization->skip(
                        fn () => $dbForPlatform->createDocument('rules', new Document([
                            '$id' => $ruleId,
                            'projectId' => $project->getId(),
                            'projectInternalId' => $project->getSequence(),
                            'domain' => $domain,
                            'type' => 'deployment',
                            'trigger' => 'deployment',
                            'deploymentId' => $deployment->getId(),
                            'deploymentInternalId' => $deployment->getSequence(),
                            'deploymentResourceType' => 'site',
                            'deploymentResourceId' => $resourceId,
                            'deploymentResourceInternalId' => $resourceInternalId,
                            'deploymentVcsProviderBranch' => $providerBranch,
                            'status' => 'verified',
                            'certificateId' => '',
                            'search' => implode(' ', [$ruleId, $domain]),
                            'owner' => 'Appwrite',
                            'region' => $project->getAttribute('region')
                        ]))
                    );
                    $bus->dispatch(new RuleCreated($rule->getArrayCopy()));

                    // VCS branch preview
                    $branchDomain = null;
                    if (!empty($providerBranch)) {
                        try {
                            $branchDomain = $authorization->skip(fn () => ComputeBase::branchDomain($project, $resource, $providerBranch, $sitesDomain, $dbForPlatform));
                        } catch (\InvalidArgumentException $error) {
                            // Deploy without a branch preview rather than store an unreachable rule
                            Console::warning('Skipping branch preview rule: ' . $error->getMessage());
                        }
                    }

                    if ($branchDomain !== null) {
                        $domain = $branchDomain;
                        $ruleId = md5($domain);
                        try {
                            $rule = $authorization->skip(
                                fn () => $dbForPlatform->createDocument('rules', new Document([
                                    '$id' => $ruleId,
                                    'projectId' => $project->getId(),
                                    'projectInternalId' => $project->getSequence(),
                                    'domain' => $domain,
                                    'type' => 'deployment',
                                    'trigger' => 'deployment',
                                    'deploymentId' => $deployment->getId(),
                                    'deploymentInternalId' => $deployment->getSequence(),
                                    'deploymentResourceType' => 'site',
                                    'deploymentResourceId' => $resourceId,
                                    'deploymentResourceInternalId' => $resourceInternalId,
                                    'deploymentVcsProviderBranch' => $providerBranch,
                                    'status' => 'verified',
                                    'certificateId' => '',
                                    'search' => implode(' ', [$ruleId, $domain]),
                                    'owner' => 'Appwrite',
                                    'region' => $project->getAttribute('region')
                                ]))
                            );
                            $bus->dispatch(new RuleCreated($rule->getArrayCopy()));
                        } catch (Duplicate $err) {
                            // Ignore, rule already exists; will be updated by builds worker
                        }
                    }

                    // VCS commit preview
                    if (!empty($providerCommitHash)) {
                        $domain = ComputeBase::commitDomain($project, $resource, $providerCommitHash, $sitesDomain);
                        $ruleId = md5($domain);
                        try {
                            $rule = $authorization->skip(
                                fn () => $dbForPlatform->createDocument('rules', new Document([
                                    '$id' => $ruleId,
                                    'projectId' => $project->getId(),
                                    'projectInternalId' => $project->getSequence(),
                                    'domain' => $domain,
                                    'type' => 'deployment',
                                    'trigger' => 'deployment',
                                    'deploymentId' => $deployment->getId(),
                                    'deploymentInternalId' => $deployment->getSequence(),
                                    'deploymentResourceType' => 'site',
                                    'deploymentResourceId' => $resourceId,
                                    'deploymentResourceInternalId' => $resourceInternalId,
                                    'deploymentVcsProviderBranch' => $providerBranch,
                                    'status' => 'verified',
                                    'certificateId' => '',
                                    'search' => implode(' ', [$ruleId, $domain]),
                                    'owner' => 'Appwrite',
                                    'region' => $project->getAttribute('region')
                                ]))
                            );
                            $bus->dispatch(new RuleCreated($rule->getArrayCopy()));
                        } catch (Duplicate $err) {
                            // Ignore, rule already exists; will be updated by builds worker
                        }
                    }
                }

                if ($resource->getCollection() === 'sites' && !empty($latestCommentId)) {
                    $retries = 0;
                    $lockAcquired = false;

                    while ($retries < 9) {
                        $retries++;

                        try {
                            $dbForPlatform->createDocument('vcsCommentLocks', new Document([
                                '$id' => $latestCommentId
                            ]));
                            $lockAcquired = true;
                            break;
                        } catch (\Throwable $err) {
                            if ($retries >= 9) {
                                Console::warning("Error creating vcs comment lock for " . $latestCommentId . ": " . $err->getMessage());
                            }

                            \sleep(1);
                        }
                    }

                    if ($lockAcquired) {
                        // Wrap in try/finally to ensure lock file gets deleted
                        try {
                            $rule = $authorization->skip(fn () => $dbForPlatform->getDocument('rules', $previewRuleId));

                            $previewUrl = GitAction::previewUrl($rule);

                            if (!empty($previewUrl)) {
                                $comment = new Comment($platform, $vcs->supportsCommentImages());
                                $comment->parseComment($vcs->getComment($owner, $repositoryName, $latestCommentId));
                                $comment->addBuild($project, $resource, $resourceType, $commentStatus, $deploymentId, $action, $previewUrl, $providerCommitHash);
                                $vcs->updateComment($owner, $repositoryName, $latestCommentId, $comment->generateComment());
                            }
                        } catch (\Throwable $e) {
                            Console::warning("Failed to update PR comment '{$latestCommentId}': " . $e->getMessage());
                        } finally {
                            $authorization->skip(fn () => $dbForPlatform->deleteDocument('vcsCommentLocks', $latestCommentId));
                        }
                    }
                }

                if (!empty($providerCommitHash) && $resource->getAttribute('providerSilentMode', false) === false && $resource->getAttribute('providerStatuses', true) !== false) {
                    // The deployment exists by now, so a refused report is logged like
                    // every later one: failing the push here would make a provider that
                    // retries deliveries deploy the commit again.
                    try {
                        $providerRepositoryId = $repository->getAttribute('providerRepositoryId');
                        $repositoryName = $vcs->getRepositoryName($providerRepositoryId);
                        $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);

                        // The comment above already lists this build; the check and the deployed resource are still owed
                        $authorization->skip(function () use ($vcs, $providerCommitHash, $owner, $repositoryName, $project, $resource, $deployment, $dbForPlatform, $platform) {
                            GitAction::check('waiting', $vcs, $providerCommitHash, $owner, $repositoryName, $project, $resource, $deployment, $dbForPlatform, $platform);
                            GitAction::deployment('waiting', $vcs, $providerCommitHash, $owner, $repositoryName, $project, $resource, $deployment, $dbForPlatform, $platform);
                        });
                    } catch (\Throwable $e) {
                        Console::warning("Failed to report deployment '{$deploymentId}' as waiting: " . $e->getMessage());
                    }
                }

                Span::add("{$logBase}.build.triggered", 'true');
                //TODO: Add event?
            } catch (OwnerNotFound $e) {
                // The installation is gone, so nothing can be built or reported back for it.
                Span::add("{$logBase}.build.skipped.reason", 'owner not found');
                Span::add("{$logBase}.build.skipped", 'true');
                Console::warning("Skipping repository '{$repository->getId()}': {$e->getMessage()}");
            } catch (Exception $e) {
                Span::add("{$logBase}.error", $e->getMessage());
                Span::add("{$logBase}.error.type", $e->getType());
                if ($e->getCode() < 500) {
                    Console::warning("Skipping repository '{$repository->getId()}' ({$e->getType()}): {$e->getMessage()}");
                    continue;
                }
                $errors[] = $e->getMessage();
            } catch (\Throwable $e) {
                Span::add("{$logBase}.error", $e->getMessage());
                $errors[] = $e->getMessage();
            }
        }

        if (!empty($errors)) {
            throw new Exception(Exception::GENERAL_UNKNOWN, \implode("\n", $errors));
        }
    }

    /** Validate the tenant before submission and optionally supply its build budget. */
    protected function beforeCreateGitDeployment(Document $project, Document $repository, Database $dbForPlatform, Authorization $authorization): ?int
    {
        return null;
    }

    protected function afterPullRequestClosed(Document $project, Document $repository, string $providerBranch, Database $dbForPlatform, callable $getProjectDB, Authorization $authorization): void
    {
    }

    /**
     * @param array<string, mixed> $parsedPayload
     * @param array<Document> $repositories
     */
    protected function closePullRequest(array $parsedPayload, array $repositories, Database $dbForPlatform, callable $getProjectDB, Authorization $authorization): void
    {
        $providerBranch = \strval($parsedPayload['branch'] ?? '');

        if ($parsedPayload['external'] ?? true) {
            $providerPullRequestId = $parsedPayload['pullRequestNumber'] ?? '';
            (new RepositoryPullRequestCleanup())->untrack($dbForPlatform, $authorization, $repositories, \is_int($providerPullRequestId) ? $providerPullRequestId : \strval($providerPullRequestId));

            return;
        }

        if ($providerBranch === '') {
            return;
        }

        foreach ($repositories as $repository) {
            $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $repository->getAttribute('projectId', '')));

            if ($project->isEmpty()) {
                continue;
            }

            try {
                $this->afterPullRequestClosed($project, $repository, $providerBranch, $dbForPlatform, $getProjectDB, $authorization);
            } catch (\Throwable $error) {
                Console::warning("Failed to handle the closed pull request of branch '{$providerBranch}' for repository {$repository->getId()}: {$error->getMessage()}");
            }
        }
    }

    /**
     * Reports a push the resource's triggers skipped as a neutral check, keyed
     * like the build's, so the commit says why nothing was deployed.
     *
     * The skip check shares the build's name and key, so it would replace
     * whatever the build reported. It is only written for a commit the
     * resource has never deployed, so a push of an already built commit to a
     * branch or path outside the triggers cannot turn its failed build into a
     * passing check. On providers whose deliveries are signed with the one
     * instance-wide secret it is also only written once the provider reports
     * the commit as the head of the branch or pull request (DeliveredCommit)
     * and confirms the cause, so a forged delivery cannot mark an arbitrary
     * commit as passing.
     *
     * @param string $cause what skipped the push: 'message', 'branch' or 'path'
     */
    private function reportSkip(Git $vcs, string $providerInstallationId, Document $repository, Document $project, Document $resource, Database $dbForProject, Authorization $authorization, DeliveredCommit $deliveredCommit, string $providerCommitHash, string $providerBranch, string $providerPullRequestId, string $cause, string $reason): void
    {
        if ($providerCommitHash === '' || $resource->getAttribute('providerSilentMode', false) === true || $resource->getAttribute('providerStatuses', true) === false) {
            return;
        }

        // Set while the provider is asked about the commit: a transient failure there fails the
        // delivery so it is redelivered, as on the deploy path, rather than losing the check.
        $lookingUp = false;

        try {
            $deployed = $authorization->skip(fn () => $dbForProject->findOne('deployments', [
                Query::equal('resourceInternalId', [$resource->getSequence()]),
                Query::equal('resourceType', [$resource->getCollection()]),
                Query::equal('providerCommitHash', [$providerCommitHash]),
            ]));
            if (!$deployed->isEmpty()) {
                return;
            }

            $providerRepositoryId = $repository->getAttribute('providerRepositoryId');
            $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);
            $repositoryName = $vcs->getRepositoryName($providerRepositoryId);

            $lookingUp = true;
            if (!$deliveredCommit->isTrusted($owner, $repositoryName, $providerBranch, $providerPullRequestId, $providerCommitHash)) {
                return;
            }

            // Past the commit and branch, the delivery body is the sender's word, so only a
            // cause the provider confirms is reported: the branch is the one the commit heads,
            // the message is the commit's own, and changed files are not looked up.
            if (!$deliveredCommit->isInstallationScoped()) {
                $confirmed = match ($cause) {
                    'branch' => true,
                    'message' => (new Contains(VCS_DEPLOYMENT_SKIP_PATTERNS))->isValid($deliveredCommit->message($owner, $repositoryName, $providerCommitHash)),
                    default => false,
                };
                if (!$confirmed) {
                    return;
                }
            }
            $lookingUp = false;

            $vcs->updateCheck(
                $owner,
                $repositoryName,
                $providerCommitHash,
                'neutral',
                $resource->getAttribute('name'),
                // The title is all a commit status shows, so it carries the reason
                "Deployment skipped: {$reason}",
                suite: $project->getAttribute('name'),
                key: "{$project->getId()}/{$resource->getCollection()}/{$resource->getId()}",
                suiteKey: $project->getId(),
            );
        } catch (\Throwable $e) {
            if ($lookingUp && DeliveredCommit::isTransient($e)) {
                throw $e;
            }
            Console::warning("Failed to report skipped deployment for '{$resource->getId()}': " . $e->getMessage());
        }
    }
}

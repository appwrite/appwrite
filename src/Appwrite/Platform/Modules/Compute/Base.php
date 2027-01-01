<?php

namespace Appwrite\Platform\Modules\Compute;

use Appwrite\Bus\Events\RuleCreated;
use Appwrite\Bus\Events\RuleUpdated;
use Appwrite\Deployment\Deployments;
use Appwrite\Event\Message\Build as BuildMessage;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Filter\BranchDomain as BranchDomainFilter;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Compute\Validator\Specification as SpecificationValidator;
use Appwrite\Platform\Permission as AppwritePermission;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\FunctionRuntimes;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Storage\Device;
use Utopia\System\System;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\RepositoryNotFound;

class Base extends Action
{
    use AppwritePermission;

    /**
     * Get default specification based on plan and available specifications.
     *
     * @param array $plan The billing plan configuration
     * @return string The appropriate default specification
     */
    protected function getDefaultSpecification(array $plan, string $planKey = 'runtimeSpecifications', string $fallback = APP_COMPUTE_SPECIFICATION_DEFAULT, bool $preferFallback = false): string
    {
        $specifications = Config::getParam('specifications', []);

        if (empty($specifications)) {
            return $fallback;
        }

        $specificationValidator = new SpecificationValidator(
            $plan,
            $specifications,
            System::getEnv('_APP_COMPUTE_CPUS', 0),
            System::getEnv('_APP_COMPUTE_MEMORY', 0),
            $planKey
        );
        $allowedSpecifications = $specificationValidator->getAllowedSpecifications();

        if (empty($allowedSpecifications)) {
            return $fallback;
        }

        if ($preferFallback && !array_key_exists($planKey, $plan) && \in_array($fallback, $allowedSpecifications)) {
            return $fallback;
        }

        // If there is no plan use the highest specification
        if (empty($plan)) {
            return end($allowedSpecifications);
        }

        // Otherwise, use the lowest specification available in the plan
        return $allowedSpecifications[0];
    }

    /**
     * Specifications this instance can run, flagged by the plan's `$planKey`
     * list. Ones larger than the plan's largest stay with `enabled` false so
     * clients can show what a higher plan unlocks. Smaller ones are left out:
     * builds have a floor, and no plan change makes those selectable.
     *
     * @return array<array<string, mixed>>
     */
    protected function getPlanSpecifications(array $plan, string $planKey): array
    {
        $maxCpus = System::getEnv('_APP_COMPUTE_CPUS', 0);
        $maxMemory = System::getEnv('_APP_COMPUTE_MEMORY', 0);
        $limited = \array_key_exists($planKey, $plan);

        $specifications = [];
        foreach (Config::getParam('specifications', []) as $specification) {
            // Treat 0 as no limit
            if ((!empty($maxCpus) && $specification['cpus'] > $maxCpus) || (!empty($maxMemory) && $specification['memory'] > $maxMemory)) {
                continue;
            }

            $specification['enabled'] = !$limited || \in_array($specification['slug'], $plan[$planKey], true);
            $specifications[] = $specification;
        }

        if (!$limited) {
            return $specifications;
        }

        $enabled = \array_filter($specifications, fn (array $specification) => $specification['enabled']);
        $planCpus = \max([0, ...\array_column($enabled, 'cpus')]);
        $planMemory = \max([0, ...\array_column($enabled, 'memory')]);

        return \array_values(\array_filter(
            $specifications,
            fn (array $specification) => $specification['enabled']
                || $specification['cpus'] > $planCpus
                || $specification['memory'] > $planMemory
        ));
    }

    /**
     * Builds key their cache by runtime image, so a runtime change leaves the
     * previous image's cache where no later build or delete looks for it.
     */
    protected function deleteStaleBuildCache(?Device $deviceForBuilds, string $projectId, Document $previous, Document $resource): void
    {
        if ($deviceForBuilds === null) {
            return;
        }

        try {
            $stale = Deployments::resourceCachePath($projectId, $previous);
            if ($stale === Deployments::resourceCachePath($projectId, $resource)) {
                return;
            }
            $deviceForBuilds->delete($stale);
        } catch (\Throwable $th) {
            // The update is already saved; a cache left behind costs storage, not correctness
            Console::warning('Failed to delete stale build cache for ' . $resource->getId() . ': ' . $th->getMessage());
        }
    }

    /**
     * Owner and name of a repository linked through the installation.
     *
     * @return array{0: string, 1: string}
     */
    protected function resolveInstallationRepository(Git $adapter, Document $installation, string $providerRepositoryId): array
    {
        try {
            $owner = $adapter->getOwnerName($installation->getAttribute('providerInstallationId', ''), (int) $providerRepositoryId);
            $repositoryName = $adapter->getRepositoryName($providerRepositoryId);

            // Installation-wide webhooks are matched by repository id, so the repository must belong to this installation
            if (\in_array(Git::WEBHOOK_SCOPE_INSTALLATION, $adapter->getSupportedWebhookScopes(), true)) {
                $repository = $adapter->getRepository($owner, $repositoryName);
                if (\strval($repository['id'] ?? '') !== $providerRepositoryId) {
                    throw new RepositoryNotFound('Repository not found.');
                }
                if (!$adapter->hasAccessToAllRepositories()) {
                    $adapter->getInstallationRepository($repositoryName);
                }
            }
        } catch (RepositoryNotFound) {
            throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
        }

        return [$owner, $repositoryName];
    }

    /**
     * Templates can pin a version range (e.g. "0.3.*"); codeload only takes a
     * concrete ref, so resolve a range to the highest matching tag. Templates
     * are public github.com repositories regardless of the resource's own
     * provider, so this always uses the GitHub adapter.
     */
    public static function resolveTemplateRef(VcsFactory $vcsFactory, string $owner, string $repository, string $type, string $reference): string
    {
        if ($type !== Git::CLONE_TYPE_TAG || ! \str_contains($reference, '*')) {
            return $reference;
        }

        try {
            $tags = $vcsFactory->fromProvider('github')->listTags($owner, $repository, $reference);

            return \end($tags) ?: $reference;
        } catch (\Throwable) {
            // Fall back to the raw reference; the build surfaces a bad ref.
            return $reference;
        }
    }

    public function redeployVcsFunction(Request $request, Document $function, Document $project, Document $installation, Database $dbForProject, BuildPublisher $publisherForBuilds, Document $template, Git $vcs, bool $activate, Deployments $deployments, int $buildTimeout, array $platform = [], string $referenceType = 'branch', string $reference = ''): Document
    {
        // A template is committed to the repository before its build is admitted, so refuse a frozen runtime first.
        if (!$template->isEmpty()) {
            RuntimeStages::current()->assertBuildable($function->getAttribute('runtime', ''), new \DateTimeImmutable(), 'functions');
        }

        $deploymentId = Id::unique();
        $entrypoint = $function->getAttribute('entrypoint', '');
        $providerInstallationId = $installation->getAttribute('providerInstallationId', '');
        if (empty($providerInstallationId)) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }
        $providerRepositoryId = $function->getAttribute('providerRepositoryId', '');
        $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);
        try {
            $repositoryName = $vcs->getRepositoryName($providerRepositoryId);
            if (empty($repositoryName)) {
                throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
            }
        } catch (RepositoryNotFound $e) {
            throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
        }

        $commitDetails = [];
        $branchUrl = "";
        $providerBranch = "";

        // TODO: Support tag in future
        if ($referenceType === 'branch') {
            $providerBranch = empty($reference) ? $function->getAttribute('providerBranch', 'main') : $reference;
            $branchUrl = $vcs->getBranchUrl($owner, $repositoryName, $providerBranch);
            try {
                $commitDetails = $vcs->getLatestCommit($owner, $repositoryName, $providerBranch);
            } catch (\Throwable $error) {
                // Ignore; deployment can continue
            }
        } elseif ($referenceType === 'commit') {
            try {
                $commitDetails = $vcs->getCommit($owner, $repositoryName, $reference);
            } catch (\Throwable $error) {
                // Ignore; deployment can continue
            }
        } else {
            // Fallback till we have tag support here
            // Goal is to set providerBranch, so build worker knows what to clone as base
            // Without this, clone command would be cloning empty branch, and failing
            $providerBranch = $function->getAttribute('providerBranch', 'main');
            $branchUrl = $vcs->getBranchUrl($owner, $repositoryName, $providerBranch);
        }

        $repositoryUrl = $vcs->getRepositoryUrl($owner, $repositoryName);

        $deployment = new Document([
            '$id' => $deploymentId,
            'resourceId' => $function->getId(),
            'resourceInternalId' => $function->getSequence(),
            'resourceType' => 'functions',
            'entrypoint' => $entrypoint,
            'buildCommands' => $function->getAttribute('commands', ''),
            'startCommand' => $function->getAttribute('startCommand', ''),
            'type' => 'vcs',
            'installationId' => $installation->getId(),
            'installationInternalId' => $installation->getSequence(),
            'providerRepositoryId' => $providerRepositoryId,
            'repositoryId' => $function->getAttribute('repositoryId', ''),
            'repositoryInternalId' => $function->getAttribute('repositoryInternalId', ''),
            'providerBranchUrl' => $branchUrl,
            'providerRepositoryName' => $repositoryName,
            'providerRepositoryOwner' => $owner,
            'providerRepositoryUrl' => $repositoryUrl,
            'providerCommitHash' => $commitDetails['commitHash'] ?? '',
            'providerCommitAuthorUrl' => $commitDetails['commitAuthorUrl'] ?? '',
            'providerCommitAuthor' => $commitDetails['commitAuthor'] ?? '',
            'providerCommitMessage' => mb_strimwidth($commitDetails['commitMessage'] ?? '', 0, 255, '...'),
            'providerCommitUrl' => $commitDetails['commitUrl'] ?? '',
            'providerBranch' => $providerBranch,
            'providerRootDirectory' => $function->getAttribute('providerRootDirectory', ''),
            'activate' => $activate,
        ]);

        // Build a plain (non-template) VCS deployment through $deployments.
        // Template-into-repo pushes go through the Builds worker, which does the
        // git write and then hands the build to the jobs-service itself.
        if ($template->isEmpty()) {
            $ref = $deployment->getAttribute('providerCommitHash') ?: $deployment->getAttribute('providerBranch');
            $deployment = $deployments->createFromVcs(
                $function,
                $deployment,
                $buildTimeout,
                $vcs,
                $owner,
                $repositoryName,
                $ref,
                $function->getAttribute('providerRootDirectory', ''),
                $installation,
            );
        } else {
            $deployment = $dbForProject->createDocument('deployments', new Document([
                '$permissions' => Deployments::permissions(),
                ...$deployment->getArrayCopy(),
                'status' => 'waiting',
            ]));
            $deployments->enforceAdmission($function, $deployment);

            self::enqueueTemplateBuild($dbForProject, $publisherForBuilds, new BuildMessage(
                project: $project,
                resource: $function,
                deployment: $deployment,
                type: BUILD_TYPE_DEPLOYMENT,
                template: $template,
                platform: $platform,
                timeout: $buildTimeout,
                installation: $installation,
            ));
        }

        return $deployment;
    }

    public function redeployVcsSite(Request $request, Document $site, Document $project, Document $installation, Database $dbForProject, Database $dbForPlatform, BuildPublisher $publisherForBuilds, Document $template, Git $vcs, bool $activate, Authorization $authorization, Deployments $deployments, int $buildTimeout, Bus $bus, array $platform, string $referenceType = 'branch', string $reference = ''): Document
    {
        if (!$template->isEmpty()) {
            RuntimeStages::current()->assertBuildable($site->getAttribute('buildRuntime', ''), new \DateTimeImmutable(), 'sites');
        }

        $deploymentId = Id::unique();
        $providerInstallationId = $installation->getAttribute('providerInstallationId', '');
        if (empty($providerInstallationId)) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }
        $providerRepositoryId = $site->getAttribute('providerRepositoryId', '');
        $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);
        try {
            $repositoryName = $vcs->getRepositoryName($providerRepositoryId);
            if (empty($repositoryName)) {
                throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
            }
        } catch (RepositoryNotFound $e) {
            throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
        }

        $commitDetails = [];
        $branchUrl = "";
        $providerBranch = "";

        // TODO: Support tag in future
        if ($referenceType === 'branch') {
            $providerBranch = empty($reference) ? $site->getAttribute('providerBranch', 'main') : $reference;
            $branchUrl = $vcs->getBranchUrl($owner, $repositoryName, $providerBranch);
            try {
                $commitDetails = $vcs->getLatestCommit($owner, $repositoryName, $providerBranch);
            } catch (\Throwable $error) {
                // Ignore; deployment can continue
            }
        } elseif ($referenceType === 'commit') {
            try {
                $commitDetails = $vcs->getCommit($owner, $repositoryName, $reference);
            } catch (\Throwable $error) {
                // Ignore; deployment can continue
            }
        } else {
            // Fallback till we have tag support here
            // Goal is to set providerBranch, so build worker knows what to clone as base
            // Without this, clone command would be cloning empty branch, and failing
            $providerBranch = $site->getAttribute('providerBranch', 'main');
            $branchUrl = $vcs->getBranchUrl($owner, $repositoryName, $providerBranch);
        }

        $repositoryUrl = $vcs->getRepositoryUrl($owner, $repositoryName);

        $commands = [];
        if (!empty($site->getAttribute('installCommand', ''))) {
            $commands[] = $site->getAttribute('installCommand', '');
        }
        if (!empty($site->getAttribute('buildCommand', ''))) {
            $commands[] = $site->getAttribute('buildCommand', '');
        }

        $deployment = $dbForProject->createDocument('deployments', new Document([
            '$id' => $deploymentId,
            '$permissions' => Deployments::permissions(),
            'resourceId' => $site->getId(),
            'resourceInternalId' => $site->getSequence(),
            'resourceType' => 'sites',
            'buildCommands' => implode(' && ', $commands),
            'startCommand' => $site->getAttribute('startCommand', ''),
            'buildOutput' => $site->getAttribute('outputDirectory', ''),
            'adapter' => $site->getAttribute('adapter', ''),
            'fallbackFile' => $site->getAttribute('fallbackFile', ''),
            'type' => 'vcs',
            'installationId' => $installation->getId(),
            'installationInternalId' => $installation->getSequence(),
            'providerRepositoryId' => $providerRepositoryId,
            'repositoryId' => $site->getAttribute('repositoryId', ''),
            'repositoryInternalId' => $site->getAttribute('repositoryInternalId', ''),
            'providerBranchUrl' => $branchUrl,
            'providerRepositoryName' => $repositoryName,
            'providerRepositoryOwner' => $owner,
            'providerRepositoryUrl' => $repositoryUrl,
            'providerCommitHash' => $commitDetails['commitHash'] ?? '',
            'providerCommitAuthorUrl' => $commitDetails['commitAuthorUrl'] ?? '',
            'providerCommitAuthor' => $commitDetails['commitAuthor'] ?? '',
            'providerCommitMessage' => mb_strimwidth($commitDetails['commitMessage'] ?? '', 0, 255, '...'),
            'providerCommitUrl' => $commitDetails['commitUrl'] ?? '',
            'providerBranch' => $providerBranch,
            'providerRootDirectory' => $site->getAttribute('providerRootDirectory', ''),
            'activate' => $activate,
        ]));

        $sitesDomain = $platform['sitesDomain'];
        $domain = Id::unique() . "." . $sitesDomain;

        // TODO: (@Meldiron) Remove after 1.7.x migration
        $isMd5 = System::getEnv('_APP_RULES_FORMAT') === 'md5';
        $ruleId = $isMd5 ? md5($domain) : Id::unique();

        $rule = $authorization->skip(
            fn () => $dbForPlatform->createDocument('rules', new Document([
                '$id' => $ruleId,
                'projectId' => $project->getId(),
                'projectInternalId' => $project->getSequence(),
                'domain' => $domain,
                'trigger' => 'deployment',
                'type' => 'deployment',
                'deploymentId' => $deployment->getId(),
                'deploymentInternalId' => $deployment->getSequence(),
                'deploymentResourceType' => 'site',
                'deploymentResourceId' => $site->getId(),
                'deploymentResourceInternalId' => $site->getSequence(),
                'deploymentVcsProviderBranch' => $providerBranch,
                'status' => 'verified',
                'certificateId' => '',
                'search' => implode(' ', [$ruleId, $domain]),
                'owner' => 'Appwrite',
                'region' => $project->getAttribute('region')
            ]))
        );
        $bus->dispatch(new RuleCreated($rule->getArrayCopy()));

        if (!empty($commitDetails['commitHash'])) {
            $domain = self::commitDomain($project, $site, $commitDetails['commitHash'], $sitesDomain);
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
                        'deploymentResourceId' => $site->getId(),
                        'deploymentResourceInternalId' => $site->getSequence(),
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

        // VCS branch preview
        $branchDomain = null;
        if (!empty($providerBranch)) {
            try {
                $branchDomain = $authorization->skip(fn () => self::branchDomain($project, $site, $providerBranch, $sitesDomain, $dbForPlatform));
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
                        'deploymentResourceId' => $site->getId(),
                        'deploymentResourceInternalId' => $site->getSequence(),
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

        $this->updateEmptyManualRule($project, $site, $deployment, $dbForPlatform, $authorization, $bus);

        // Plain VCS deployments build through $deployments; template-into-repo
        // pushes go through the Builds worker (same split as redeployVcsFunction).
        if ($template->isEmpty()) {
            $ref = $deployment->getAttribute('providerCommitHash') ?: $deployment->getAttribute('providerBranch');
            $deployment = $deployments->createFromVcs(
                $site,
                $deployment,
                $buildTimeout,
                $vcs,
                $owner,
                $repositoryName,
                $ref,
                $site->getAttribute('providerRootDirectory', ''),
                $installation,
            );
        } else {
            $deployments->enforceAdmission($site, $deployment);

            self::enqueueTemplateBuild($dbForProject, $publisherForBuilds, new BuildMessage(
                project: $project,
                resource: $site,
                deployment: $deployment,
                type: BUILD_TYPE_DEPLOYMENT,
                template: $template,
                platform: $platform,
                timeout: $buildTimeout,
                installation: $installation,
            ));
        }

        return $deployment;
    }

    private static function enqueueTemplateBuild(Database $dbForProject, BuildPublisher $publisherForBuilds, BuildMessage $message): void
    {
        try {
            if ($publisherForBuilds->enqueue($message) === false) {
                throw new Exception(Exception::GENERAL_UNKNOWN, 'Failed to queue the build.', 500);
            }
        } catch (\Throwable $error) {
            $deployment = $message->deployment;

            // The worker may have claimed the build before the acknowledgement was lost.
            if ($deployment->getAttribute('status') === 'waiting' && $deployment->getAttribute('buildStartedAt') === null) {
                try {
                    Deployments::transitionBuild($dbForProject, $deployment, new Document([
                        'status' => 'failed',
                        'buildLogs' => "\nAn internal error occurred while building. Please try again, and contact support if the problem persists.\n",
                        'buildEndedAt' => DateTime::now(),
                    ]));
                } catch (\Throwable) {
                    Console::warning('Could not record a refused deployment build for ' . $deployment->getId());
                }
            }

            throw $error;
        }
    }

    /**
     * Get the preview domain for a branch of a site.
     *
     * If the branch already has a preview URL in an old format, keep it so links
     * people have shared don't break. Otherwise, use the current format.
     *
     * @throws \InvalidArgumentException When the domain is not a valid hostname
     */
    public static function branchDomain(Document $project, Document $site, string $branch, string $sitesDomain, Database $dbForPlatform): string
    {
        $input = [
            'branch' => $branch,
            'resourceId' => $site->getId(),
            'projectId' => $project->getId(),
            'sitesDomain' => $sitesDomain,
        ];
        $filter = new BranchDomainFilter();

        foreach ($filter->oldDomains($input) as $domain) {
            if (self::ownsBranchRule($dbForPlatform->getDocument('rules', md5($domain)), $project, $site, $branch)) {
                return $domain;
            }
        }

        return $filter->apply($input);
    }

    /**
     * The resource's preview domain for a commit. The project-and-resource hash
     * keeps the hostname unique per site, so two projects (or two sites) building
     * the same commit cannot collide on one global preview rule and have one
     * project's build served under another's commit URL.
     */
    public static function commitDomain(Document $project, Document $resource, string $commitHash, string $sitesDomain): string
    {
        $resourceProjectHash = \substr(\hash('sha256', $project->getId() . ':' . $resource->getId()), 0, BranchDomainFilter::RESOURCE_HASH_LENGTH);

        return \strtolower('commit-' . \substr($commitHash, 0, 16) . '-' . $resourceProjectHash . '.' . $sitesDomain);
    }

    /**
     * Whether a rule is the preview rule of this site's branch.
     */
    public static function ownsBranchRule(Document $rule, Document $project, Document $site, string $branch): bool
    {
        return !$rule->isEmpty()
            && (string) $rule->getAttribute('projectInternalId') === (string) $project->getSequence()
            && $rule->getAttribute('deploymentResourceType') === 'site'
            && (string) $rule->getAttribute('deploymentResourceInternalId') === (string) $site->getSequence()
            && $rule->getAttribute('deploymentVcsProviderBranch') === $branch;
    }

    /**
     * Create or repoint the site's branch-preview rule — and any manual rules
     * pinned to the branch — at a successfully built deployment.
     */
    public static function activateBranchPreviewRule(Document $project, Document $site, Document $deployment, Database $dbForPlatform, Bus $bus, string $sitesDomain): void
    {
        // Template deployments reuse providerBranch for their resolved ref
        // (tags included), which must not mint a preview domain.
        $branchName = $deployment->getAttribute('providerBranch', '');
        if (empty($branchName) || empty($deployment->getAttribute('installationId'))) {
            return;
        }

        try {
            $domain = self::branchDomain($project, $site, $branchName, $sitesDomain, $dbForPlatform);
        } catch (\InvalidArgumentException $error) {
            // Skip only the preview rule: manual rules pinned to the branch
            // below still follow the deployment.
            Console::warning('Skipping branch preview rule: ' . $error->getMessage());
            $domain = null;
        }

        if ($domain !== null) {
            $ruleId = md5($domain);

            try {
                $rule = $dbForPlatform->createDocument('rules', new Document([
                    '$id' => $ruleId,
                    'projectId' => $project->getId(),
                    'projectInternalId' => $project->getSequence(),
                    'domain' => $domain,
                    'type' => 'deployment',
                    'trigger' => 'deployment',
                    'deploymentId' => $deployment->getId(),
                    'deploymentInternalId' => $deployment->getSequence(),
                    'deploymentResourceType' => 'site',
                    'deploymentResourceId' => $site->getId(),
                    'deploymentResourceInternalId' => $site->getSequence(),
                    'deploymentVcsProviderBranch' => $branchName,
                    'status' => 'verified',
                    'certificateId' => '',
                    'search' => implode(' ', [$ruleId, $domain]),
                    'owner' => 'Appwrite',
                    'region' => $project->getAttribute('region'),
                ]));
                $bus->dispatch(new RuleCreated($rule->getArrayCopy()));
            } catch (Duplicate) {
                if (self::ownsBranchRule($dbForPlatform->getDocument('rules', $ruleId), $project, $site, $branchName)) {
                    $rule = $dbForPlatform->updateDocument('rules', $ruleId, new Document([
                        'deploymentId' => $deployment->getId(),
                        'deploymentInternalId' => $deployment->getSequence(),
                    ]));
                    $bus->dispatch(new RuleUpdated($rule->getArrayCopy()));
                } else {
                    Console::warning("Skipping branch preview rule: {$domain} is held by another resource.");
                }
            }
        }

        foreach ($dbForPlatform->cursor('rules', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('type', ['deployment']),
            Query::equal('deploymentResourceInternalId', [$site->getSequence()]),
            Query::equal('deploymentResourceType', ['site']),
            Query::equal('deploymentVcsProviderBranch', [$branchName]),
            Query::equal('trigger', ['manual']),
        ], batchSize: 25) as $rule) {
            $rule = $dbForPlatform->updateDocument('rules', $rule->getId(), new Document([
                'deploymentId' => $deployment->getId(),
                'deploymentInternalId' => $deployment->getSequence(),
            ]));
            $bus->dispatch(new RuleUpdated($rule->getArrayCopy()));
        }
    }

    /**
     * Update empty manual rule for deployment.
     * In case of first deployment, deployment ID will be empty in the rules, so we need to update it here.
     *
     * @param \Utopia\Database\Document $project
     * @param \Utopia\Database\Document $resource
     * @param \Utopia\Database\Document $deployment
     * @param \Utopia\Database\Database $dbForPlatform
     * @return void
     */
    public static function updateEmptyManualRule(Document $project, Document $resource, Document $deployment, Database $dbForPlatform, Authorization $authorization, Bus $bus)
    {
        $resourceType = $resource->getCollection() === 'sites' ? 'site' : 'function';

        $queries = [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('deploymentResourceInternalId', [$resource->getSequence()]),
            Query::equal('deploymentResourceType', [$resourceType]),
            Query::equal('deploymentId', ['']),
            Query::equal('type', ['deployment']),
            Query::equal('trigger', ['manual']),
            // A branch-pinned rule is bound by the build of its own branch, not
            // by whichever deployment happens to be the resource's first.
            Query::equal('deploymentVcsProviderBranch', ['']),
        ];
        foreach ($dbForPlatform->cursor('rules', $queries, batchSize: 25) as $rule) {
            $rule = $authorization->skip(fn () => $dbForPlatform->updateDocument('rules', $rule->getId(), new Document([
                'deploymentId' => $deployment->getId(),
                'deploymentInternalId' => $deployment->getSequence(),
            ])));
            $bus->dispatch(new RuleUpdated($rule->getArrayCopy()));
        }
    }

    /**
     * Responds with the runtime versions `$kind` (functions or sites) enables,
     * with each one's lifecycle stage and dates. Functions and Sites list the
     * same catalog; only the enabled versions differ.
     *
     * @param array<mixed> $queries
     */
    protected function listRuntimes(string $kind, bool $includeTotal, array $queries, Response $response): void
    {
        $allowList = Config::getParam('runtimes-enabled')[$kind];

        $stages = RuntimeStages::current();
        $now = new \DateTimeImmutable();
        $date = fn (string $id, string $stage): ?string => $stages->date($id, $stage)?->format(\DateTimeInterface::RFC3339_EXTENDED);

        $runtimes = [];
        foreach (Config::getParam('runtimes') as $id => $runtime) {
            if (!empty($allowList) && !\in_array($id, $allowList, true)) {
                continue;
            }

            $runtimes[] = new Document([
                '$id' => $id,
                'key' => $runtime['key'],
                'name' => $runtime['name'],
                'version' => $runtime['version'],
                'base' => $runtime['base'],
                'image' => $runtime['image'],
                'logo' => $runtime['logo'],
                'supports' => $runtime['supports'],
                'stage' => $stages->stage($id, $now),
            ]);
        }

        $list = new StaticList('runtimes', FunctionRuntimes::attributes(), $runtimes);
        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        // The lifecycle dates aren't queryable, so they are attached after the query.
        foreach ($documents as $document) {
            $id = $document->getId();
            $document
                ->setAttribute('deprecatedAt', $date($id, RuntimeStages::DEPRECATED))
                ->setAttribute('frozenAt', $date($id, RuntimeStages::FROZEN))
                ->setAttribute('migratedAt', $date($id, RuntimeStages::MIGRATED))
                ->setAttribute('removedAt', $date($id, RuntimeStages::REMOVED))
                ->setAttribute('replacement', $stages->replacement($id));
        }

        $response->dynamic(new Document([
            'total' => $total,
            'runtimes' => $documents,
        ]), Response::MODEL_RUNTIME_LIST);
    }
}

<?php

namespace Appwrite\Platform\Modules\VCS\Http\GitHub\Authorize\External;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\VCS\Http\GitHub\Deployment;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Utopia\Bus\Bus;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;
use Utopia\VCS\Exception\RepositoryNotFound;

class Update extends Action
{
    use HTTP;
    use Deployment;

    public static function getName()
    {
        return 'updateExternalDeployment';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/vcs/github/installations/:installationId/repositories/:repositoryId')
            ->desc('Update external deployment (authorize)')
            ->groups(['api', 'vcs'])
            ->label('scope', 'vcs.write')
            ->label('sdk', new Method(
                namespace: 'vcs',
                group: 'repositories',
                name: 'updateExternalDeployments',
                description: '/docs/references/vcs/update-external-deployments.md',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_NOCONTENT,
                        model: Response::MODEL_NONE,
                    )
                ]
            ))
            ->param('installationId', '', new Text(256), 'Installation Id')
            ->param('repositoryId', '', new Text(256), 'VCS Repository Id')
            ->param('providerPullRequestId', '', new Text(256), 'GitHub Pull Request Id')
            ->inject('vcsFactory')
            ->inject('response')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->inject('bus')
            ->inject('getProjectDB')
            ->inject('deploymentsFactory')
            ->inject('platform')
            ->callback($this->action(...));
    }

    public function action(
        string $installationId,
        string $repositoryId,
        string $providerPullRequestId,
        VcsFactory $vcsFactory,
        Response $response,
        Document $project,
        Database $dbForPlatform,
        Authorization $authorization,
        Bus $bus,
        callable $getProjectDB,
        callable $deploymentsFactory,
        array $platform
    ) {
        $installation = $dbForPlatform->getDocument('installations', $installationId);

        if ($installation->isEmpty()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        if ($installation->getAttribute('projectInternalId') !== $project->getSequence()) {
            throw new Exception(Exception::INSTALLATION_NOT_FOUND);
        }

        $repository = $authorization->skip(fn () => $dbForPlatform->findOne('repositories', [
            Query::equal('$id', [$repositoryId]),
            Query::equal('projectInternalId', [$project->getSequence()])
        ]));

        if ($repository->isEmpty()) {
            throw new Exception(Exception::REPOSITORY_NOT_FOUND);
        }

        if (\in_array($providerPullRequestId, $repository->getAttribute('providerPullRequestIds', []))) {
            throw new Exception(Exception::PROVIDER_CONTRIBUTION_CONFLICT);
        }

        $providerPullRequestIds = \array_unique(\array_merge($repository->getAttribute('providerPullRequestIds', []), [$providerPullRequestId]));

        $repository = $authorization->skip(fn () => $dbForPlatform->updateDocument('repositories', $repository->getId(), new Document(['providerPullRequestIds' => $providerPullRequestIds])));

        $providerInstallationId = $installation->getAttribute('providerInstallationId');
        $vcs = $vcsFactory->fromInstallation($installation);

        $repositories = [$repository];
        $providerRepositoryId = $repository->getAttribute('providerRepositoryId');

        try {
            $providerRepositoryName = $vcs->getRepositoryName($providerRepositoryId);
        } catch (RepositoryNotFound $e) {
            throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
        }

        $owner = $vcs->getOwnerName($providerInstallationId, (int) $providerRepositoryId);
        $pullRequestResponse = $vcs->getPullRequest($owner, $providerRepositoryName, $providerPullRequestId);

        $providerRepositoryUrl = $pullRequestResponse['head']['repo']['html_url'] ?? '';
        $providerRepositoryOwner = $pullRequestResponse['head']['repo']['owner']['login'] ?? '';
        $providerBranch = \explode(':', $pullRequestResponse['head']['label'])[1] ?? '';
        $providerBranchUrl = "$providerRepositoryUrl/tree/$providerBranch";
        $providerCommitHash = $pullRequestResponse['head']['sha'] ?? '';

        try {
            $commitDetails = $vcs->getCommit($providerRepositoryOwner, $providerRepositoryName, $providerCommitHash);
        } catch (\Throwable) {
            $commitDetails = [];
        }
        $providerCommitMessage = $commitDetails["commitMessage"] ?? '';
        $providerCommitUrl = $commitDetails["commitUrl"] ?? '';
        $providerCommitAuthor = $commitDetails["commitAuthor"] ?? '';
        $providerCommitAuthorUrl = $commitDetails["commitAuthorUrl"] ?? '';

        try {
            $prFiles = $vcs->getPullRequestFiles($owner, $providerRepositoryName, $providerPullRequestId);
        } catch (\Throwable $e) {
            // Without affected files, path triggers can't filter, so resources are listed on the pull request whatever paths they watch.
            Console::warning("Failed to fetch files of pull request '{$providerPullRequestId}': " . $e->getMessage());
            $prFiles = [];
        }
        $providerAffectedFiles = [
            ...array_column($prFiles, 'filename'),
            // Only renamed files include previous_filename; skip missing values from other file changes.
            ...array_filter(array_column($prFiles, 'previous_filename'))
        ];

        $this->createGitDeployments($vcs, $providerInstallationId, $repositories, $providerBranch, $providerBranchUrl, $providerRepositoryName, $providerRepositoryUrl, $providerRepositoryOwner, $providerCommitHash, $providerCommitAuthor, $providerCommitAuthorUrl, $providerCommitMessage, $providerCommitUrl, $providerPullRequestId, $providerAffectedFiles, true, $dbForPlatform, $authorization, $bus, $getProjectDB, $platform, $deploymentsFactory);

        $response->noContent();
    }
}

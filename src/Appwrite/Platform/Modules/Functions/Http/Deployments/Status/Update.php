<?php

namespace Appwrite\Platform\Modules\Functions\Http\Deployments\Status;

use Appwrite\Deployment\Deployments;
use Appwrite\Deployment\GitAction;
use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Locking\Locks;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Transaction as TransactionException;
use Utopia\Database\Exception\Unconfirmed as UnconfirmedException;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Lock\Exception\Contention;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateDeploymentStatus';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/functions/:functionId/deployments/:deploymentId/status')
            ->httpAlias('/v1/functions/:functionId/deployments/:deploymentId/build')
            ->desc('Update deployment status')
            ->groups(['api', 'functions'])
            ->label('scope', 'functions.write')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('audits.event', 'deployment.update')
            ->label('audits.resource', 'function/{request.functionId}')
            ->label('usage.resource', 'function/{request.functionId}')
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'deployments',
                name: 'updateDeploymentStatus',
                description: <<<EOT
                Cancel an ongoing function deployment build. If the build is already in progress, it will be stopped and marked as canceled. If the build hasn't started yet, it will be marked as canceled without executing. You cannot cancel builds that have already completed (status 'ready') or failed. The response includes the final build status and details.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_DEPLOYMENT,
                    )
                ]
            ))
            ->param('functionId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Function ID.', false, ['dbForProject'])
            ->param('deploymentId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Deployment ID.', false, ['dbForProject'])
            ->inject('response')
            ->inject('dbForProject')
            ->inject('queueForEvents')
            ->inject('deployments')
            ->inject('locks')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('vcsFactory')
            ->inject('platform')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $functionId,
        string $deploymentId,
        Response $response,
        Database $dbForProject,
        Event $queueForEvents,
        Deployments $deployments,
        Locks $locks,
        Document $project,
        Database $dbForPlatform,
        VcsFactory $vcsFactory,
        array $platform,
        Authorization $authorization,
    ) {
        $function = $dbForProject->getDocument('functions', $functionId);

        if ($function->isEmpty()) {
            throw new Exception(Exception::FUNCTION_NOT_FOUND);
        }

        $deployment = $dbForProject->getDocument('deployments', $deploymentId);

        if ($deployment->isEmpty()) {
            throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
        }

        if (
            $deployment->getAttribute('resourceId') !== $function->getId()
            || $deployment->getAttribute('resourceType') !== 'functions'
        ) {
            throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
        }

        if (\in_array($deployment->getAttribute('status'), ['ready', 'failed'])) {
            throw new Exception(Exception::BUILD_ALREADY_COMPLETED);
        }

        // Write under the Jobs worker's per-deployment lock: its handlers
        // read-modify-write buildLogs, and an unserialized cancel write here
        // loses the closing log line to an in-flight append. Read under it too:
        // the handler waited for may have added log lines or completed the build.
        $cancel = function () use ($dbForProject, $deploymentId) {
            $isRetry = false;

            while (true) {
                $deployment = $dbForProject->getDocument('deployments', $deploymentId);

                if ($deployment->isEmpty()) {
                    throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
                }

                if (\in_array($deployment->getAttribute('status'), ['ready', 'failed'])) {
                    throw new Exception(Exception::BUILD_ALREADY_COMPLETED);
                }

                // The write before was stored after all.
                if ($isRetry && $deployment->getAttribute('status') === 'canceled') {
                    return $deployment;
                }

                try {
                    return $dbForProject->updateDocument('deployments', $deploymentId, new Document($this->cancel($deployment)));
                } catch (TransactionException | UnconfirmedException $error) {
                    if ($isRetry) {
                        throw $error;
                    }

                    $isRetry = true;
                }
            }
        };

        try {
            $deployment = $locks->withLock(Deployments::lock($project->getSequence(), $deploymentId), 30, $cancel, 10.0);
        } catch (Contention) {
            $deployment = $cancel();
        }

        // Best-effort cleanup — the deployment is already marked 'canceled'.
        try {
            $deployments->cancel($deploymentId);
        } catch (\Throwable) {
        }

        // Also best-effort: the provider's check would otherwise wait on a build that never finishes.
        $authorization->skip(fn () => GitAction::report('canceled', $deployment, $project, $dbForProject, $dbForPlatform, $vcsFactory, $platform));

        $queueForEvents
            ->setParam('functionId', $function->getId())
            ->setParam('deploymentId', $deployment->getId());

        $response->dynamic($deployment, Response::MODEL_DEPLOYMENT);
    }

    /**
     * The sparse update marking a build canceled. No worker writes the closing
     * log line for a canceled build, so it is appended here.
     *
     * @return array<string, mixed>
     */
    private function cancel(Document $deployment): array
    {
        $startTime = new \DateTime($deployment->getAttribute('buildStartedAt', 'now'));
        $endTime = new \DateTime('now');
        $logs = $deployment->getAttribute('buildLogs', '') . "\033[90m[" . \date('H:i:s') . "] \033[90m[\033[0mappwrite\033[90m]\033[33m Build has been canceled. \033[0m\n";

        return [
            'buildEndedAt' => DateTime::now(),
            'buildDuration' => $endTime->getTimestamp() - $startTime->getTimestamp(),
            'status' => 'canceled',
            // The byte cut can split a multibyte character, which MySQL rejects.
            'buildLogs' => \mb_scrub(\substr($logs, -APP_LOG_LENGTH_LIMIT), 'UTF-8'),
        ];
    }
}

<?php

namespace Appwrite\Platform\Modules\Distribution\Http\Distribution\Runners;

use Appwrite\Abuse\Limit;
use Appwrite\Distribution\Runners;
use Appwrite\Event\Message\DistributionBuild as DistributionBuildMessage;
use Appwrite\Event\Message\DistributionBuildAction;
use Appwrite\Event\Publisher\DistributionBuild as DistributionBuildPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;

/**
 * Revokes a runner with the operator's enrolment secret. Its token stops working, and the
 * builds it held are queued again for another runner. The host can enrol again until the
 * enrolment secret is rotated.
 */
class Delete extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'deleteRunner';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/distribution/runners/:runnerId')
            ->desc('Delete runner')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('docs', false)
            ->label('abuse', [Limit::failures(['ip'], 10)])
            ->param('runnerId', '', new UID(), 'Runner ID.')
            ->inject('request')
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->inject('publisherForDistributionBuilds')
            ->callback($this->action(...));
    }

    public function action(
        string $runnerId,
        Request $request,
        Response $response,
        Database $dbForPlatform,
        Authorization $authorization,
        DistributionBuildPublisher $publisherForDistributionBuilds,
    ): void {
        // Operators switch Distribution on with _APP_DISTRIBUTION. The api hook enforces it by SDK namespace, which internal routes do not carry.
        if (System::getEnv('_APP_DISTRIBUTION', 'disabled') !== 'enabled') {
            throw new Exception(Exception::GENERAL_SERVICE_DISABLED);
        }

        $secret = System::getEnv('_APP_DISTRIBUTION_RUNNER_SECRET', '');
        if ($secret === '') {
            throw new Exception(Exception::USER_UNAUTHORIZED, 'Runner enrolment is disabled.');
        }

        $header = $request->getHeaderLine('authorization');
        if (!\str_starts_with($header, 'Bearer ') || !\hash_equals($secret, \substr($header, \strlen('Bearer ')))) {
            throw new Exception(Exception::USER_UNAUTHORIZED, 'Invalid runner enrolment secret.');
        }

        $released = $authorization->skip(fn () => (new Runners($dbForPlatform))->revoke($runnerId));

        foreach ($released as $lease) {
            $project = $authorization->skip(fn () => $this->project($dbForPlatform, $lease));
            if ($project->isEmpty()) {
                continue;
            }

            $publisherForDistributionBuilds->enqueue(new DistributionBuildMessage(
                project: $project,
                action: DistributionBuildAction::Reconcile,
                id: (string) $lease->getAttribute('buildId', ''),
            ));
        }

        $response->noContent();
    }

    /**
     * The lease's project, or an empty document when the project is gone or was replaced under the same ID.
     */
    private function project(Database $dbForPlatform, Document $lease): Document
    {
        $project = $dbForPlatform->getDocument('projects', (string) $lease->getAttribute('projectId', ''));
        if ((string) $project->getSequence() !== (string) $lease->getAttribute('projectInternalId', '')) {
            return new Document();
        }

        return $project;
    }
}

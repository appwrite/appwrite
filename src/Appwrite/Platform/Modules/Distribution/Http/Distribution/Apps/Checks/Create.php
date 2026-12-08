<?php

namespace Appwrite\Platform\Modules\Distribution\Http\Distribution\Apps\Checks;

use Appwrite\Abuse\Limit;
use Appwrite\Distribution\Checks;
use Appwrite\Distribution\Platform;
use Appwrite\Distribution\Stores;
use Appwrite\Distribution\Submissions;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\UID;
use Utopia\Distribution\Exception\Conflict;
use Utopia\Distribution\Exception\Invalid;
use Utopia\Distribution\Exception\RateLimited;
use Utopia\Distribution\Exception\Unavailable;
use Utopia\Lock\Exception\Contention;
use Utopia\Platform\Scope\HTTP;
use Utopia\Pools\Group;
use Utopia\System\System;
use Utopia\Validator\Text;

class Create extends Action
{
    use HTTP;

    private const int ABUSE_LIMIT = 60;

    private const int ABUSE_PERIOD = 60;

    private const int LOCK_TTL = 120;

    private const float LOCK_TIMEOUT = 2.0;

    public static function getName(): string
    {
        return 'createCheck';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/distribution/apps/:appId/checks')
            ->desc('Create check')
            ->groups(['api', 'distribution'])
            ->label('scope', 'distribution.read')
            ->label('resourceType', RESOURCE_TYPE_DISTRIBUTION_APPS)
            ->label('abuse', [Limit::attempts(['projectId', 'url'], self::ABUSE_LIMIT, seconds: self::ABUSE_PERIOD, everyone: true)])
            ->label('sdk', new Method(
                namespace: 'distribution',
                group: 'checks',
                name: 'createCheck',
                description: <<<EOT
                Run preflight checks for a target and a store track: the track, the store connection, the app in the store, the signing identity and the REST API of the project. Pass an artifact to check it instead of the signing identity: whether it is ready, built for the platform and identifier of the target, signed, and higher than the latest version in the store. Without an artifact, an iOS target also needs an online macOS runner with the Xcode label of the target, and Xcode 26 or later. For the production track the store listings of the app are checked too. Store items that no store API exposes, such as privacy labels, data safety and export compliance, are reported as warnings with `manualActionRequired` set. The check runs synchronously and is not saved. `ready` is false while any issue has the `error` severity.

                Issues are problems you can fix. While another submission or check holds the store app of the connection, the store is not called and a `store_busy` warning says so. When the store cannot be reached or rate limits the check, the request fails with `distribution_store_unavailable` and can be retried. When the store refuses the request itself, it fails with `distribution_connection_invalid`.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_DISTRIBUTION_CHECK,
                    )
                ],
                // Hidden until Distribution is generally available; preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
            ))
            ->param('appId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'App ID.', false, ['dbForProject'])
            ->param('targetId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Target ID.', false, ['dbForProject'])
            ->param('track', '', new Text(64, 0), 'Store track to check for. Leave empty to use the default track of the target, or the internal testing track of the store when the target has none.', true)
            ->param('artifactId', '', fn (Database $dbForProject) => new Text($dbForProject->getMaxUidLength(), 0), 'ID of an artifact of the app to check for the target. Leave empty to check the signing identity of the target instead.', true, ['dbForProject'])
            ->inject('response')
            ->inject('dbForProject')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('distributionStores')
            ->inject('locks')
            ->inject('pools')
            ->callback($this->action(...));
    }

    public function action(
        string $appId,
        string $targetId,
        string $track,
        string $artifactId,
        Response $response,
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Stores $distributionStores,
        callable $locks,
        Group $pools,
    ): void {
        $app = $dbForProject->getDocument('distributionApps', $appId);

        if ($app->isEmpty()) {
            throw new Exception(Exception::DISTRIBUTION_APP_NOT_FOUND);
        }

        $target = $dbForProject->getDocument('distributionTargets', $targetId);

        if ($target->isEmpty() || $target->getAttribute('appInternalId') !== $app->getSequence()) {
            throw new Exception(Exception::DISTRIBUTION_TARGET_NOT_FOUND);
        }

        $artifact = $artifactId === '' ? null : $dbForProject->getDocument('distributionArtifacts', $artifactId);

        if ($artifact !== null && ($artifact->isEmpty() || $artifact->getAttribute('appInternalId') !== $app->getSequence())) {
            throw new Exception(Exception::DISTRIBUTION_ARTIFACT_NOT_FOUND);
        }

        $track = $track ?: ((string) $target->getAttribute('track', '') ?: Stores::testing(Stores::provider(Platform::from((string) $target->getAttribute('platform', '')))));
        $connectionId = (string) $target->getAttribute('connectionId', '');
        $connection = $connectionId === '' ? new Document() : $dbForProject->getDocument('distributionConnections', $connectionId);

        try {
            $check = $this->check(new Checks($dbForProject, $distributionStores, $dbForPlatform, $project), $locks, $pools, $dbForProject, $app, $target, $track, $artifact, $connection);
        } catch (RateLimited|Unavailable $unavailable) {
            throw new Exception(Exception::DISTRIBUTION_STORE_UNAVAILABLE, $unavailable->getMessage(), previous: $unavailable);
        } catch (Invalid|Conflict $rejected) {
            throw new Exception(Exception::DISTRIBUTION_CONNECTION_INVALID, $rejected->getMessage(), previous: $rejected);
        }

        $response->dynamic(new Document($check), Response::MODEL_DISTRIBUTION_CHECK);
    }

    /**
     * @return array<string, mixed>
     */
    private function check(Checks $checks, callable $locks, Group $pools, Database $dbForProject, Document $app, Document $target, string $track, ?Document $artifact, Document $connection): array
    {
        if ($connection->isEmpty()) {
            return $checks->run($app, $target, $track, $artifact);
        }

        try {
            $identifier = (string) $target->getAttribute('identifier', '');

            return $locks(
                Submissions::storeLock($connection, $identifier),
                self::LOCK_TTL,
                fn (): array => Submissions::guard($dbForProject, $pools, $connection, $identifier, fn (): array => $checks->run($app, $target, $track, $artifact)),
                self::LOCK_TIMEOUT,
            );
        } catch (Contention) {
            return $checks->run($app, $target, $track, $artifact, contended: true);
        }
    }
}

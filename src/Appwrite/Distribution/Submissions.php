<?php

namespace Appwrite\Distribution;

use Appwrite\Distribution\Artifact\Status as ArtifactStatus;
use Appwrite\Distribution\Build\Status as BuildStatus;
use Appwrite\Distribution\Check\Code;
use Appwrite\Distribution\Check\Severity;
use Appwrite\Distribution\Connection\Status as ConnectionStatus;
use Appwrite\Distribution\Release\Status as ReleaseStatus;
use Appwrite\Distribution\Submission\Checkpoint;
use Appwrite\Distribution\Submission\Status;
use Appwrite\Distribution\Submission\Step;
use Appwrite\Event\Message\DistributionSubmission as DistributionSubmissionMessage;
use Appwrite\Event\Message\DistributionSubmissionAction;
use Appwrite\Event\Publisher\DistributionSubmission as DistributionSubmissionPublisher;
use Appwrite\Extend\Exception;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Distribution\App;
use Utopia\Distribution\Exception as StoreException;
use Utopia\Distribution\Exception\Conflict;
use Utopia\Distribution\Exception\Invalid;
use Utopia\Distribution\Exception\NotFound;
use Utopia\Distribution\Exception\RateLimited;
use Utopia\Distribution\Exception\Unauthorized;
use Utopia\Distribution\Exception\Unavailable;
use Utopia\Distribution\Issue;
use Utopia\Distribution\Release;
use Utopia\Distribution\State;
use Utopia\Lock\Distributed;
use Utopia\Lock\Exception\Contention;
use Utopia\Pools\Group;
use Utopia\Storage\Device;

readonly class Submissions
{
    public const array ACTIVE = [
        Status::Waiting->value,
        Status::Validating->value,
        Status::Uploading->value,
        Status::Processing->value,
        Status::Pending->value,
        Status::Reviewing->value,
        Status::Approved->value,
        Status::Halted->value,
    ];

    public const int CLAIM = 90;

    public const int HOLD = 3900;

    public const int PROBE = 120;

    public const string ERROR_REJECTED = 'store_rejected';

    public const string RELEASED_ON_APPROVAL = 'The submission was created with automatic set to true, so Apple makes it available as soon as it is approved and it cannot be published by hand. Only a submission created with automatic set to false waits to be published.';

    public const string ERROR_COMPLIANCE = 'MISSING_EXPORT_COMPLIANCE';

    public const string COMPLIANCE_MISSING = 'The build is missing export compliance information. Answer it in App Store Connect, or set configuration.usesNonExemptEncryption to false on the target when the app uses no non-exempt encryption. The submission is sent for review once the build has an answer.';

    /**
     * The release status an Advance message saw before its submission was created, so the worker announces the
     * change creating the submission made even when it loads the release after that change.
     */
    public const string RELEASE_STATUS = 'releaseStatus';

    private const array BACKOFF = [60, 300, 900, 3600];

    private const int BACKOFF_LIMIT = 86400;

    private const int INTERVAL_MOVING = 2;

    private const int INTERVAL_WAITING = 15;

    private const int INTERVAL_ROLLOUT = 60;

    private const int CONTROL_ATTEMPTS = 5;

    private const string ISSUE_VERSION_CONFLICT = 'apkUpgradeVersionConflict';

    private const string ISSUE_APPLICATION_NOT_FOUND = 'applicationNotFound';

    private const string ISSUE_EDIT_COMMITTED = 'editAlreadyCommitted';

    private const string ISSUE_IN_REVIEW = 'CHANGES_ALREADY_IN_REVIEW';

    private const string ISSUE_ATTRIBUTE_REQUIRED = 'ENTITY_ERROR.ATTRIBUTE.REQUIRED';

    private const string FIELD_ENCRYPTION = '/data/attributes/usesNonExemptEncryption';

    private const string STATE_ABSENT = 'NOT_FOUND';

    private const string STATE_UNSUBMITTED = 'PREPARE_FOR_SUBMISSION';

    private const array ISSUES_CREDENTIAL = ['invalid_grant', 'UNAUTHENTICATED', 'authError', 'NOT_AUTHORIZED'];

    private const array STATES = [
        State::STATUS_PROCESSING => Status::Processing,
        State::STATUS_PENDING => Status::Pending,
        State::STATUS_REVIEWING => Status::Reviewing,
        State::STATUS_APPROVED => Status::Approved,
        State::STATUS_PUBLISHED => Status::Published,
        State::STATUS_REJECTED => Status::Rejected,
        State::STATUS_HALTED => Status::Halted,
    ];

    private const array REJECTIONS = [
        'DEVELOPER_REJECTED' => Status::Canceled,
        'REPLACED_WITH_NEW_VERSION' => Status::Canceled,
        'PROCESSING_EXCEPTION' => Status::Failed,
        'EXPIRED' => Status::Canceled,
    ];

    private const array RELEASED = [Step::Released->value, Step::Settled->value];

    private const array ROLLING = [State::STATUS_PUBLISHED, State::STATUS_HALTED];

    public function __construct(
        private Database $dbForProject,
        private Document $project,
        private Stores $stores,
        private Schedules $schedules,
        private Device $deviceForDistribution,
        private DistributionSubmissionPublisher $publisher,
        private ?Group $pools = null,
    ) {
    }

    public static function isActive(string $status, float $rollout): bool
    {
        return \in_array($status, self::ACTIVE, true) || ($status === Status::Published->value && $rollout < 1.0);
    }

    public static function isReleasedOnApproval(Document $submission): bool
    {
        return $submission->getAttribute('provider') === Provider::Apple->value
            && $submission->getAttribute('status') === Status::Approved->value
            && $submission->getAttribute('automatic', true) !== false;
    }

    public static function lock(string $projectInternalId, string $submissionId): string
    {
        return "distribution:submission:{$projectInternalId}:{$submissionId}";
    }

    public static function storeLock(Document $connection, string $identifier): string
    {
        if (Stores::isExclusive($connection)) {
            return 'distribution:store:' . Provider::Google->value . ':' . \hash('sha256', Stores::identity($connection) . ':' . $identifier);
        }

        return "distribution:store:{$connection->getSequence()}:{$connection->getId()}:{$identifier}";
    }

    /**
     * Held from the claim of a Google upload until its edit closes, across every project on the host, because
     * opening an edit invalidates the other open edits of the same service account and package. It is not the
     * store lock, which each step takes for one store call and does not re-enter.
     */
    public static function claimLock(Document $connection, string $identifier): string
    {
        return self::storeLock($connection, $identifier) . ':claim';
    }

    /**
     * Opening a Google edit invalidates the other open edits of the same service account and package.
     */
    public static function isContended(Database $dbForProject, Document $connection, string $identifier, string $submissionId = ''): bool
    {
        if (!Stores::isExclusive($connection)) {
            return false;
        }

        $targets = self::targets($dbForProject, $connection, $identifier);

        if ($targets === []) {
            return false;
        }

        $others = $dbForProject->find('distributionSubmissions', [
            Query::equal('targetInternalId', $targets),
            Query::equal('status', self::ACTIVE),
            Query::notEqual('$id', $submissionId),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]);

        return \array_any($others, static function (Document $other): bool {
            $external = $other->getAttribute('external', []);

            return \is_array($external) && (self::isClaimed($external) || self::isEditing($external));
        });
    }

    /**
     * Runs one store call while no submission of any project can open a Google edit of the same service account
     * and package. The claim key is taken for at most PROBE seconds on lock-pool connections popped only to take
     * it and to let it go, so no connection is held while the store call runs. Apple stores have no claim.
     *
     * @template T
     * @param callable(): T $callback
     * @return T
     *
     * @throws Contention while another submission holds the edit, or while the lock pool cannot be reached
     */
    public static function guard(Database $dbForProject, ?Group $pools, Document $connection, string $identifier, callable $callback, string $submissionId = ''): mixed
    {
        if (!Stores::isExclusive($connection)) {
            return $callback();
        }

        if (self::isContended($dbForProject, $connection, $identifier, $submissionId)) {
            throw new Contention("Another submission holds a Google edit of {$identifier}.");
        }

        if ($pools === null) {
            return $callback();
        }

        $key = self::claimLock($connection, $identifier);
        $token = self::acquire($pools, $key, self::PROBE) ?? throw new Contention("Another submission holds the Google edit claimed by {$key}.");

        try {
            return $callback();
        } finally {
            self::free($pools, $key, $token);
        }
    }

    /**
     * The store's latest version code, read while no submission holds a Google edit of the package.
     *
     * @throws Contention while another submission holds the edit, or while the lock pool cannot be reached
     */
    public function latest(Document $connection, string $identifier): int
    {
        return self::guard($this->dbForProject, $this->pools, $connection, $identifier, fn (): int => $this->stores->connection($connection)->latestVersionCode($identifier));
    }

    /**
     * Extends the claim of a Google edit by HOLD seconds. False once another submission holds it.
     *
     * @throws Contention while the lock pool cannot be reached
     */
    public static function refresh(Group $pools, string $key, string $token): bool
    {
        return self::redis($pools, static fn (\Redis $redis): bool => (new Distributed($redis, $key, self::HOLD))->adopt($token)->refresh());
    }

    /**
     * Google keeps every bundle a committed edit uploaded, so an artifact Appwrite already released can go
     * to another track without a new upload. An artifact belongs to one app, whose one Android target and
     * its connection carry the release, so the same artifact is the same binary on the same package.
     */
    public static function isPromotion(Database $dbForProject, Document $connection, Document $artifact, string $submissionId = ''): bool
    {
        $versionCode = (string) $artifact->getAttribute('versionCode', '');

        if (!Stores::isExclusive($connection) || $artifact->isEmpty() || !\ctype_digit($versionCode)) {
            return false;
        }

        $prior = $dbForProject->findOne('distributionSubmissions', [
            Query::equal('artifactInternalId', [(string) $artifact->getSequence()]),
            Query::equal('step', self::RELEASED),
            Query::notEqual('$id', $submissionId),
        ]);

        $external = $prior->getAttribute('external', []);

        if ($prior->isEmpty() || !\is_array($external) || ($external['packageName'] ?? null) !== $artifact->getAttribute('identifier')) {
            return false;
        }

        $released = $external['versionCode'] ?? null;

        return (\is_int($released) || \is_string($released)) && (string) $released === $versionCode;
    }

    public static function interval(string $status, float $rollout): int
    {
        return match (Status::tryFrom($status)) {
            Status::Waiting, Status::Validating, Status::Uploading, Status::Processing => self::INTERVAL_MOVING,
            Status::Pending, Status::Reviewing, Status::Approved, Status::Halted => self::INTERVAL_WAITING,
            Status::Published => $rollout < 1.0 ? self::INTERVAL_ROLLOUT : 0,
            default => 0,
        };
    }

    public static function backoff(int $attempt): ?int
    {
        $attempt = \max(1, $attempt);
        $rungs = \count(self::BACKOFF);
        $delay = self::BACKOFF[\min($attempt, $rungs) - 1];
        $elapsed = \array_sum(\array_slice(self::BACKOFF, 0, $attempt)) + \max(0, $attempt - $rungs) * $delay;

        return $elapsed > self::BACKOFF_LIMIT ? null : $delay;
    }

    public static function claimOf(Document $submission): string
    {
        $external = $submission->getAttribute('external', []);

        return \is_array($external) ? (string) ($external['claim']['id'] ?? '') : '';
    }

    /**
     * The Redis claim a submission holds on its Google edit. It is stored apart from the upload claim, which
     * record() and retry() drop while the edit stays open.
     *
     * @param array<string, mixed> $external
     * @return array{key: string, token: string}|null
     */
    public static function lockOf(array $external): ?array
    {
        $lock = $external['lock'] ?? null;

        if (!\is_array($lock) || !\is_string($lock['key'] ?? null) || !\is_string($lock['token'] ?? null) || $lock['token'] === '') {
            return null;
        }

        return ['key' => $lock['key'], 'token' => $lock['token']];
    }

    /**
     * Set before the store call that commits a release, so a worker that stops before recording the released step
     * leaves a submission the store may already show, not one that can still be canceled locally.
     */
    public static function isReleasing(Document $submission): bool
    {
        $external = $submission->getAttribute('external', []);

        return \is_array($external) && ($external['releasing'] ?? false) === true;
    }

    public static function isAt(Document $submission, ?Step $step): bool
    {
        return Step::tryFrom((string) $submission->getAttribute('step', '')) === $step;
    }

    public static function key(Document $target, Document $artifact, string $track): string
    {
        $platform = Platform::from((string) $target->getAttribute('platform', ''));

        return "{$target->getId()}:{$track}:" . (self::versionOf($artifact, $platform) ?: $artifact->getId());
    }

    /**
     * @return list<Document>
     */
    public function automate(Document $app, Document $target, Document $build): array
    {
        if (
            $target->getAttribute('automatic', false) !== true
            || $target->getAttribute('appInternalId') !== $app->getSequence()
            || $build->getAttribute('status') !== BuildStatus::Ready->value
        ) {
            return [];
        }

        $artifactId = (string) $build->getAttribute('artifactId', '');
        $artifact = $artifactId === '' ? new Document() : $this->dbForProject->getDocument('distributionArtifacts', $artifactId);

        if ($artifact->isEmpty() || $artifact->getAttribute('appInternalId') !== $app->getSequence()) {
            return [];
        }

        $platform = Platform::from((string) $target->getAttribute('platform', ''));
        $track = (string) $target->getAttribute('track', '') ?: Stores::testing(Stores::provider($platform));
        $key = self::key($target, $artifact, $track);

        $existing = $this->existing($app, $key);

        if (!$existing->isEmpty()) {
            $this->schedule($existing);

            return [];
        }

        $check = (new Checks($this->dbForProject, $this->stores))->run($app, $target, $track, $artifact, store: false);
        $errors = \array_filter($check['issues'], static fn (array $issue): bool => $issue['severity'] === Severity::Error->value);

        if ($errors !== []) {
            throw new Exception(Exception::DISTRIBUTION_CHECK_FAILED, \implode(' ', \array_column($errors, 'message')));
        }

        $this->accept($app, $target, $artifact, $track);
        $this->assertVersion($app, $target, $artifact, $track);

        $created = [];
        $releaseId = (string) $build->getAttribute('releaseId', '');

        if ($releaseId !== '') {
            $release = $this->dbForProject->getDocument('distributionReleases', $releaseId);

            if ($release->isEmpty() || $release->getAttribute('appInternalId') !== $app->getSequence()) {
                throw new Exception(Exception::DISTRIBUTION_RELEASE_NOT_FOUND);
            }
        } else {
            $version = (string) $artifact->getAttribute('versionName', '') ?: (string) ($artifact->getAttribute('versionCode') ?? $artifact->getAttribute('buildNumber', ''));
            $release = $this->releaseNamed($app, $version);

            if ($release->isEmpty()) {
                $drafted = $this->draft($app, $version);

                if ($drafted === null) {
                    $release = $this->releaseNamed($app, $version);
                } else {
                    $release = $drafted;
                    $created[] = $drafted;
                }
            }
        }

        $submission = $this->create($app, $release, $target, $artifact, $track, true, $key);

        if ($submission !== null) {
            $created[] = $submission;
        }

        return $created;
    }

    /**
     * Refuses an artifact the target cannot submit to the track.
     */
    public function accept(Document $app, Document $target, Document $artifact, string $track): void
    {
        if ($target->getAttribute('appInternalId') !== $app->getSequence()) {
            throw new Exception(Exception::DISTRIBUTION_TARGET_NOT_FOUND);
        }

        if ($artifact->getAttribute('appInternalId') !== $app->getSequence()) {
            throw new Exception(Exception::DISTRIBUTION_ARTIFACT_NOT_FOUND);
        }

        if ($artifact->getAttribute('status') !== ArtifactStatus::Ready->value) {
            throw new Exception(Exception::DISTRIBUTION_ARTIFACT_NOT_READY, "Artifact '{$artifact->getId()}' is '{$artifact->getAttribute('status')}'. Only a ready artifact can be submitted.");
        }

        $platform = Platform::from((string) $target->getAttribute('platform', ''));

        if ($artifact->getAttribute('platform') !== $platform->value || $artifact->getAttribute('identifier') !== $target->getAttribute('identifier')) {
            throw new Exception(Exception::DISTRIBUTION_ARTIFACT_INVALID, "Artifact '{$artifact->getId()}' was built for '{$artifact->getAttribute('identifier')}' on {$artifact->getAttribute('platform')}, but target '{$target->getId()}' ships '{$target->getAttribute('identifier')}' on {$platform->value}.");
        }

        $provider = Stores::provider($platform);
        $connectionId = (string) $target->getAttribute('connectionId', '');

        if ($connectionId === '') {
            throw new Exception(Exception::DISTRIBUTION_CONNECTION_INVALID, "Target '{$target->getId()}' has no store connection. Attach one with updateTarget before submitting.");
        }

        $connection = $this->dbForProject->getDocument('distributionConnections', $connectionId);

        if ($connection->isEmpty()) {
            throw new Exception(Exception::DISTRIBUTION_CONNECTION_NOT_FOUND);
        }

        if ($connection->getAttribute('provider') !== $provider->value) {
            throw new Exception(Exception::DISTRIBUTION_CONNECTION_INVALID, "A '{$platform->value}' target needs a '{$provider->value}' connection.");
        }

        $tracks = $this->stores->tracks($provider);

        if ($track === '') {
            throw new Exception(Exception::DISTRIBUTION_TRACK_INVALID, 'Pass a track or set a default track on the target. Use one of: ' . \implode(', ', $tracks) . '.');
        }

        if (!\in_array($track, $tracks, true)) {
            throw new Exception(Exception::DISTRIBUTION_TRACK_INVALID, "Track '{$track}' is not a valid track for {$platform->value}. Use one of: " . \implode(', ', $tracks) . '.');
        }

        $configuration = $target->getAttribute('configuration', []);

        if (Stores::isMissingGroups($track, \is_array($configuration) ? $configuration : [])) {
            throw new Exception(Exception::DISTRIBUTION_TRACK_INVALID, Checks::GROUPS_REQUIRED);
        }
    }

    /**
     * Refuses a version the target already submitted to the track, unless that submission failed or was canceled.
     */
    public function assertVersion(Document $app, Document $target, Document $artifact, string $track): void
    {
        $platform = Platform::from((string) $target->getAttribute('platform', ''));
        $version = self::versionOf($artifact, $platform);

        if ($version === '') {
            return;
        }

        $attribute = self::versionAttribute($platform);
        $artifacts = $this->dbForProject->find('distributionArtifacts', [
            Query::equal('appInternalId', [$app->getSequence()]),
            Query::equal('identifier', [$artifact->getAttribute('identifier')]),
            Query::equal($attribute, [$artifact->getAttribute($attribute)]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]);

        $submitted = $this->dbForProject->count('distributionSubmissions', [
            Query::equal('targetInternalId', [$target->getSequence()]),
            Query::equal('track', [$track]),
            Query::equal('artifactInternalId', \array_map(static fn (Document $document): string => (string) $document->getSequence(), $artifacts)),
            Query::equal('status', \array_values(\array_diff(Status::values(), [Status::Failed->value, Status::Canceled->value]))),
        ], 1);

        if ($submitted > 0) {
            throw new Exception(Exception::DISTRIBUTION_VERSION_INVALID, "Version {$version} was already submitted to the '{$track}' track. Submit an artifact with a higher version code.");
        }
    }

    /**
     * Refuses a rollout outside (0, 1], and a staged one for Apple, whose phased release percentages are fixed.
     */
    public static function assertRollout(Provider $provider, float $rollout): void
    {
        if (\is_nan($rollout) || $rollout <= 0.0 || $rollout > 1.0) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "rollout" must be greater than 0 and at most 1.');
        }

        if ($provider === Provider::Apple && $rollout < 1.0) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Apple accepts only a rollout of 1, because its phased release percentages are fixed.');
        }
    }

    /**
     * Refuses a rollout change on a released submission unless it is a published Google Play staged rollout and the change does not lower it. Google Play never lowers a staged rollout: halting it is the rollback.
     */
    public static function assertRolloutChange(Document $submission, float $rollout): void
    {
        $id = $submission->getId();
        $status = (string) $submission->getAttribute('status');
        $current = (float) $submission->getAttribute('rollout', 1.0);

        if ($status === Status::Halted->value) {
            throw new Exception(Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID, "Submission '{$id}' is halted. Resume it with updateSubmissionStatus before changing its rollout.");
        }

        if ($submission->getAttribute('provider') !== Provider::Google->value || $status !== Status::Published->value || $current >= 1.0) {
            throw new Exception(Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID, "Submission '{$id}' was already released to the store, so its rollout can change only while it is a published Google Play staged rollout.");
        }

        if (self::isHaltPending($submission)) {
            throw new Exception(Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID, "A halt is pending for submission '{$id}'. Wait for it before changing its rollout.");
        }

        if ($rollout < $current) {
            throw new Exception(Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID, "Google Play cannot lower the rollout of submission '{$id}'. Halt it with updateSubmissionStatus instead.");
        }
    }

    public static function isRaise(Document $submission, float $rollout): bool
    {
        return $submission->getAttribute('status') === Status::Published->value && $rollout > (float) $submission->getAttribute('rollout', 1.0);
    }

    public static function isHaltPending(Document $submission): bool
    {
        $external = $submission->getAttribute('external', []);

        return \is_array($external) && ($external['control']['status'] ?? null) === Status::Halted->value;
    }

    public function existing(Document $app, string $key): Document
    {
        return $this->dbForProject->findOne('distributionSubmissions', [
            Query::equal('appInternalId', [$app->getSequence()]),
            Query::equal('key', [$key]),
        ]);
    }

    public function create(Document $app, Document $release, Document $target, Document $artifact, string $track, bool $automatic, string $key, float $rollout = 1.0): ?Document
    {
        $platform = Platform::from((string) $target->getAttribute('platform', ''));

        (new Listings($this->dbForProject, $this->deviceForDistribution))->snapshot($release, $platform, $track);

        try {
            $submission = $this->dbForProject->createDocument('distributionSubmissions', new Document([
                '$id' => Id::unique(),
                'appId' => $app->getId(),
                'appInternalId' => $app->getSequence(),
                'releaseId' => $release->getId(),
                'releaseInternalId' => $release->getSequence(),
                'targetId' => $target->getId(),
                'targetInternalId' => $target->getSequence(),
                'artifactId' => $artifact->getId(),
                'artifactInternalId' => $artifact->getSequence(),
                'platform' => $platform->value,
                'provider' => Stores::provider($platform)->value,
                'track' => $track,
                'rollout' => $rollout,
                'automatic' => $automatic,
                'status' => Status::Waiting->value,
                'external' => [],
                'key' => $key,
                'attempt' => 0,
            ]));
        } catch (Duplicate) {
            return null;
        }

        $this->schedule($submission);
        $changed = $this->derive($submission, $release);
        $this->publisher->enqueue(new DistributionSubmissionMessage(
            project: $this->project,
            action: DistributionSubmissionAction::Advance,
            id: $submission->getId(),
            data: $changed ? [self::RELEASE_STATUS => (string) $release->getAttribute('status', '')] : [],
        ));

        return $submission;
    }

    public function schedule(Document $submission): void
    {
        $minutes = self::interval((string) $submission->getAttribute('status', ''), (float) $submission->getAttribute('rollout', 1.0));

        if ($minutes > 0) {
            $this->schedules->ensure($this->project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION, $submission, $minutes);
        }
    }

    public function validate(Document $submission, Document $target, Document $artifact): Document
    {
        $submission = $this->transition($submission, Status::Validating);

        if ($artifact->getAttribute('status') !== ArtifactStatus::Ready->value) {
            return $this->terminate($submission, Exception::DISTRIBUTION_ARTIFACT_NOT_READY, 'The artifact is not ready to submit.');
        }

        if ($artifact->getAttribute('platform') !== $target->getAttribute('platform') || $artifact->getAttribute('identifier') !== $target->getAttribute('identifier')) {
            return $this->terminate($submission, Exception::DISTRIBUTION_CHECK_FAILED, 'The artifact does not match the platform and identifier of the target.');
        }

        if (empty($target->getAttribute('connectionId'))) {
            return $this->terminate($submission, Exception::DISTRIBUTION_CHECK_FAILED, 'The target has no store connection.');
        }

        $app = $this->dbForProject->getDocument('distributionApps', (string) $submission->getAttribute('appId', ''));
        $track = (string) $submission->getAttribute('track', '');
        $checks = new Checks($this->dbForProject, $this->stores);
        $connection = $this->dbForProject->getDocument('distributionConnections', (string) $target->getAttribute('connectionId'));

        try {
            $check = $this->probe($submission, $connection, fn (): array => $checks->run($app, $target, $track, $artifact));
        } catch (Contention) {
            $check = $checks->run($app, $target, $track, $artifact, store: false);
        }

        $errors = \array_filter($check['issues'], static fn (array $issue): bool => $issue['severity'] === Severity::Error->value);

        if ($errors !== []) {
            return $this->terminate($submission, Exception::DISTRIBUTION_CHECK_FAILED, \implode(' ', \array_column($errors, 'message')));
        }

        return $this->advance($submission, Step::Validated);
    }

    public function locate(Document $submission, Document $target, Document $connection): Document
    {
        try {
            $app = $this->probe($submission, $connection, fn (): App => $this->stores->connection($connection)->app((string) $target->getAttribute('identifier', '')));
        } catch (Contention) {
            return $submission;
        }

        if ($app->id !== $target->getAttribute('storeAppId')) {
            $this->dbForProject->updateDocument('distributionTargets', $target->getId(), new Document([
                'storeAppId' => $app->id,
            ]));
        }

        if (Provider::tryFrom((string) $submission->getAttribute('provider', '')) === Provider::Apple) {
            (new Webhooks($this->dbForProject, $this->stores))->register($this->project, $connection, $target, $app->id);
        }

        return $this->advance($submission, Step::Located);
    }

    public function claim(Document $submission): ?Document
    {
        $external = $this->external($submission);

        if (!self::isAt($submission, Step::Located) || !$this->isLive($submission) || self::isClaimed($external)) {
            return null;
        }

        $connection = $this->connection($submission);

        if ($this->contended($submission, $connection)) {
            return null;
        }

        $key = $this->claimKey($submission, $connection);

        if ($key !== null) {
            $lock = $this->hold($key, self::lockOf($external));

            if ($lock === null) {
                return null;
            }

            $external['lock'] = $lock;
        }

        $external['claim'] = ['id' => Id::unique(), 'expiresAt' => DateTime::addSeconds(new \DateTime(), self::CLAIM)];

        try {
            return $this->transition($submission, Status::Uploading, ['external' => $external]);
        } catch (\Throwable $error) {
            $this->unlock($external);

            throw $error;
        }
    }

    /**
     * @return array<string, mixed>|null
     */
    public function upload(Document $submission, Document $artifact, Document $connection): ?array
    {
        $external = $this->external($submission);
        $store = $this->stores->connection($connection);
        $upload = $this->stores->upload($artifact, $this->deviceForDistribution);

        if (empty($external['editId']) && empty($external['checkpoint'])) {
            if (self::isPromotion($this->dbForProject, $connection, $artifact, $submission->getId())) {
                return $store->promote($upload->identifier, $upload->build);
            }

            $latest = \ctype_digit($upload->build) ? $store->latestVersionCode($upload->identifier) : null;

            if ($latest !== null && $latest >= (int) $upload->build) {
                throw new Exception(Exception::DISTRIBUTION_VERSION_INVALID, "Version code {$upload->build} is not higher than {$latest}, the highest version code the store already has.");
            }
        }

        try {
            return $store->upload($upload, Checkpoint::restore($external), new Checkpoint($this->dbForProject, $submission->getId(), self::claimOf($submission), $this->pools));
        } catch (Contention) {
            return null;
        }
    }

    /**
     * @param array<string, mixed> $result
     */
    public function record(Document $submission, string $claim, array $result): Document
    {
        $external = $this->external($submission);

        if (!self::isAt($submission, Step::Located) || ($external['claim']['id'] ?? null) !== $claim || !$this->isLive($submission)) {
            return $submission;
        }

        unset($external['checkpoint'], $external['claim']);

        return $this->advance($submission, Step::Uploaded, ['external' => [...$external, ...$result]], Status::Processing);
    }

    public function process(Document $submission, Document $connection): Document
    {
        $external = $this->external($submission);
        $processed = $this->stores->connection($connection)->processed($external);

        if ($processed === null) {
            return $submission;
        }

        return $this->advance($submission, Step::Processed, ['external' => [...$external, ...$processed]]);
    }

    public function release(Document $submission, Document $release, Document $target, Document $artifact, Document $connection): Document
    {
        $kept = $this->keep($submission, $connection);

        if ($kept === null) {
            return $submission;
        }

        $submission = $kept;
        $store = $this->stores->connection($connection);
        $external = $this->external($submission);

        $provider = Provider::tryFrom((string) $submission->getAttribute('provider', ''));

        if ($provider === Provider::Google && $this->isRetried($submission) && $this->isShown($store->state($external, (string) $submission->getAttribute('track', '')))) {
            return $this->committed($submission);
        }

        $external = (new Listings($this->dbForProject, $this->deviceForDistribution))->sync($store, $submission, $release, $target, $artifact, $external);

        if (Listings::isPending($external)) {
            return $this->update($submission, [
                'external' => $external,
                'retryAt' => DateTime::addSeconds(new \DateTime(), (int) self::backoff(Listings::polls($external))),
            ]);
        }

        $submission = $this->update($submission, ['external' => [...$this->external($submission), 'releasing' => true]]);
        $external = $store->release($this->stores->release($submission, $release, $target, $artifact), $external);
        unset($external['lock']);

        $released = $this->advance($submission, Step::Released, [
            'external' => $external,
            'submittedAt' => $submission->getAttribute('submittedAt') ?? DateTime::now(),
            'errorCode' => null,
            'errorMessage' => null,
        ]);
        $this->unlock($this->external($submission));

        return $released;
    }

    public function settle(Document $submission, Document $connection): Document
    {
        return $this->reconcile($submission, $this->releaseOf($submission), $connection);
    }

    public function control(Document $submission, Document $connection, string $status, ?float $rollout = null): Document
    {
        if (!\in_array($submission->getAttribute('step'), self::RELEASED, true)) {
            if (Status::tryFrom($status) !== Status::Canceled) {
                return $submission;
            }

            if (!self::isReleasing($submission)) {
                return $this->cancel($submission);
            }

            try {
                $shown = $this->probe($submission, $connection, fn (): bool => $this->isShown($this->stores->connection($connection)->state($this->external($submission), (string) $submission->getAttribute('track', ''))));
            } catch (Contention) {
                return $this->defer($submission, $status, null, $this->attemptOf($submission, $status, null));
            }

            if (!$shown) {
                return $this->cancel($submission);
            }

            $submission = $this->committed($submission);
        }

        if (Status::tryFrom($status) === Status::Published && $rollout !== null && (self::isHaltPending($submission) || $this->isStale($submission, $rollout))) {
            return $submission;
        }

        try {
            return $this->probe($submission, $connection, fn (): Document => $this->command($submission, $this->releaseOf($submission), $connection, $status, $rollout));
        } catch (Contention) {
            return $this->defer($submission, $status, $rollout, $this->attemptOf($submission, $status, $rollout));
        }
    }

    public function reconcile(Document $submission, Document $release, Document $connection): Document
    {
        if (!$this->isLive($submission)) {
            $this->schedules->stop($this->project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION, $submission->getId());

            return $submission;
        }

        try {
            return $this->probe($submission, $connection, function () use ($submission, $release, $connection): Document {
                $pending = $this->external($submission)['control'] ?? null;

                if (\is_array($pending) && \is_string($pending['status'] ?? null)) {
                    return $this->command($submission, $release, $connection, $pending['status'], self::rolloutOf($pending));
                }

                return $this->observe($submission, $release, $connection);
            });
        } catch (Contention) {
            return $submission;
        }
    }

    /**
     * Works from the stored submission, so a caller holding the document from before the failed step does not
     * overwrite what that step wrote, such as the releasing marker set before a store commit.
     */
    public function fail(Document $submission, \Throwable $error): Document
    {
        $stored = $this->dbForProject->getDocument('distributionSubmissions', $submission->getId());
        $submission = $stored->isEmpty() ? $submission : $stored;

        if (!$this->isLive($submission)) {
            return $submission;
        }

        $codes = $error instanceof StoreException
            ? \array_map(static fn (Issue $issue): string => $issue->code, $error->getIssues())
            : [];

        return match (true) {
            $error instanceof Exception => $this->reject($submission, $error->getType(), $error->getMessage()),
            $error instanceof Unauthorized && ($error->isCredential() || \array_intersect(self::ISSUES_CREDENTIAL, $codes) !== []) => $this->reject($submission, Exception::DISTRIBUTION_CONNECTION_INVALID, $error->getMessage()),
            \in_array(self::ISSUE_VERSION_CONFLICT, $codes, true) => $this->terminate($submission, Exception::DISTRIBUTION_VERSION_INVALID, $error->getMessage()),
            $error instanceof NotFound && \in_array(self::ISSUE_APPLICATION_NOT_FOUND, $codes, true) => $this->terminate($submission, Code::StoreAppMissing->value, $error->getMessage()),
            $error instanceof NotFound && \in_array(self::ISSUE_EDIT_COMMITTED, $codes, true) && $submission->getAttribute('step') === Step::Processed->value => $this->committed($submission),
            $error instanceof NotFound && Stores::isReupload($error) => $this->reupload($submission, $error),
            $error instanceof Conflict && \in_array(self::ISSUE_IN_REVIEW, $codes, true) => $this->review($submission, $error),
            $error instanceof StoreException && self::isUnanswered($error) && self::isAt($submission, Step::Processed) => $this->unanswered($submission),
            $error instanceof StoreException && !$error instanceof RateLimited && !$error instanceof Unavailable => $this->terminate($submission, $codes[0] ?? self::ERROR_REJECTED, $error->getMessage()),
            default => $this->retry($submission, $error),
        };
    }

    private function command(Document $submission, Document $release, Document $connection, string $status, ?float $rollout = null): Document
    {
        $requested = Status::tryFrom($status);
        $store = $this->stores->connection($connection);
        $external = $this->external($submission);
        $track = (string) $submission->getAttribute('track', '');

        if ($requested === Status::Published && self::isReleasedOnApproval($submission)) {
            return $this->update($submission, [
                'errorCode' => Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID,
                'errorMessage' => self::RELEASED_ON_APPROVAL,
                'external' => $this->withoutControl($submission),
                'retryAt' => null,
            ]);
        }

        if ($requested === Status::Published && $rollout !== null && !self::isRaise($submission, $rollout)) {
            return $this->update($submission, [
                'external' => $this->withoutControl($submission),
                'retryAt' => null,
            ]);
        }

        try {
            if ($requested === Status::Canceled) {
                $store->withdraw($external);
            } elseif ($requested === Status::Halted) {
                $store->halt($external, $track);
            } elseif ($requested === Status::Published && $rollout !== null) {
                $store->rollout($external, $track, $rollout);
            } elseif ($requested === Status::Published && $submission->getAttribute('status') === Status::Halted->value) {
                $store->resume($external, $track);
            } elseif ($requested === Status::Published) {
                $store->rollout($external, $track, (float) $submission->getAttribute('rollout', 1.0));
            } else {
                return $this->update($submission, ['external' => $this->withoutControl($submission)]);
            }
        } catch (StoreException $error) {
            return $this->uncontrolled($submission, $release, $connection, $status, $rollout, $this->attemptOf($submission, $status, $rollout) + 1, $error);
        }

        return $this->observe($submission, $release, $connection, [
            'external' => $this->withoutControl($submission),
            'errorCode' => null,
            'errorMessage' => null,
        ]);
    }

    /**
     * @param array<string, mixed> $changes
     */
    private function observe(Document $submission, Document $release, Document $connection, array $changes = []): Document
    {
        if (!$this->isObservable($submission)) {
            return $this->update($submission, $changes);
        }

        $state = $this->stores->connection($connection)->state($this->external($submission), (string) $submission->getAttribute('track', ''));
        $submission = $this->apply($submission, $state, $changes);
        $this->derive($submission, $release);

        return $submission;
    }

    private function uncontrolled(Document $submission, Document $release, Document $connection, string $status, ?float $rollout, int $attempt, StoreException $error): Document
    {
        $codes = \array_map(static fn (Issue $issue): string => $issue->code, $error->getIssues());
        $transient = $error instanceof RateLimited || $error instanceof Unavailable;

        $code = match (true) {
            $transient => Exception::DISTRIBUTION_STORE_UNAVAILABLE,
            $error instanceof Invalid => Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID,
            $error instanceof Unauthorized && ($error->isCredential() || \array_intersect(self::ISSUES_CREDENTIAL, $codes) !== []) => Exception::DISTRIBUTION_CONNECTION_INVALID,
            default => $codes[0] ?? self::ERROR_REJECTED,
        };

        $changes = [
            'errorCode' => \mb_substr($code, 0, 64),
            'errorMessage' => \mb_substr($error->getMessage(), 0, 4096),
        ];

        $delay = $transient && $attempt < self::CONTROL_ATTEMPTS ? self::backoff($attempt) : null;

        if ($delay === null) {
            return $this->update($submission, [...$changes, 'external' => $this->withoutControl($submission), 'retryAt' => null]);
        }

        $changes = [
            ...$changes,
            'external' => $this->parked($submission, $status, $rollout, $attempt),
            'retryAt' => DateTime::addSeconds(new \DateTime(), $delay),
        ];

        try {
            return $this->observe($submission, $release, $connection, $changes);
        } catch (StoreException) {
            return $this->update($submission, $changes);
        }
    }

    private function defer(Document $submission, string $status, ?float $rollout, int $attempt): Document
    {
        return $this->update($submission, ['external' => $this->parked($submission, $status, $rollout, $attempt)]);
    }

    /**
     * @return array<string, mixed>
     */
    private function parked(Document $submission, string $status, ?float $rollout, int $attempt): array
    {
        return [...$this->external($submission), 'control' => ['status' => $status, 'rollout' => $rollout, 'attempt' => $attempt]];
    }

    private function isStale(Document $submission, float $rollout): bool
    {
        $pending = $this->external($submission)['control'] ?? null;

        return \is_array($pending) && self::rolloutOf($pending) !== $rollout && !self::isRaise($submission, $rollout);
    }

    private function attemptOf(Document $submission, string $status, ?float $rollout): int
    {
        $pending = $this->external($submission)['control'] ?? null;

        if (!\is_array($pending) || ($pending['status'] ?? null) !== $status || self::rolloutOf($pending) !== $rollout) {
            return 0;
        }

        return (int) ($pending['attempt'] ?? 0);
    }

    /**
     * @param array<string, mixed> $control
     */
    private static function rolloutOf(array $control): ?float
    {
        return \is_numeric($control['rollout'] ?? null) ? (float) $control['rollout'] : null;
    }

    /**
     * @return array<string, mixed>
     */
    private function withoutControl(Document $submission): array
    {
        $external = $this->external($submission);
        unset($external['control']);

        return $external;
    }

    private function cancel(Document $submission): Document
    {
        if (!$this->isLive($submission)) {
            return $submission;
        }

        $external = $this->external($submission);
        unset($external['claim'], $external['control'], $external['lock']);

        $canceled = $this->transition($submission, Status::Canceled, ['external' => $external]);
        $this->unlock($this->external($submission));
        $this->derive($canceled);

        return $canceled;
    }

    /**
     * @param array<string, mixed> $changes
     */
    private function apply(Document $submission, State $state, array $changes = []): Document
    {
        $from = Status::from((string) $submission->getAttribute('status', Status::Waiting->value));
        $to = $state->status === State::STATUS_REJECTED
            ? (self::REJECTIONS[$state->raw] ?? Status::Rejected)
            : self::STATES[$state->status];

        if ($from !== $to && !$from->canTransition($to)) {
            $to = $from;
        }

        $rollout = \in_array($state->status, self::ROLLING, true) ? $state->fraction : (float) $submission->getAttribute('rollout', 1.0);

        $changes = [
            'attempt' => 0,
            'retryAt' => null,
            ...$changes,
            'status' => $to->value,
            'storeStatus' => \mb_substr($state->raw, 0, 64),
            'rollout' => $rollout,
        ];

        $issue = $state->issues[0] ?? null;

        if ($issue !== null || $to !== $from) {
            $changes['errorCode'] = $issue === null ? null : \mb_substr($issue->code, 0, 64);
            $changes['errorMessage'] = $issue === null ? null : \mb_substr($issue->message, 0, 4096);
        }

        if (\in_array($to, [Status::Approved, Status::Rejected], true) && empty($submission->getAttribute('reviewedAt'))) {
            $changes['reviewedAt'] = DateTime::now();
        }

        if ($to === Status::Published && empty($submission->getAttribute('publishedAt'))) {
            $changes['publishedAt'] = DateTime::now();
        }

        if (!self::isActive($to->value, $rollout)) {
            $external = $changes['external'] ?? $this->external($submission);
            unset($external['control']);

            $changes['step'] = Step::Settled->value;
            $changes['external'] = $external;
            $changes['retryAt'] = null;
        }

        return $this->update($submission, $changes);
    }

    private function isRetried(Document $submission): bool
    {
        return (int) $submission->getAttribute('attempt', 0) > 0 || ($this->external($submission)['committed'] ?? false) === true || self::isReleasing($submission);
    }

    private function isShown(State $state): bool
    {
        return $state->status !== State::STATUS_PROCESSING && !\in_array($state->raw, [self::STATE_ABSENT, self::STATE_UNSUBMITTED], true);
    }

    private function isObservable(Document $submission): bool
    {
        return Provider::tryFrom((string) $submission->getAttribute('provider', '')) !== Provider::Apple
            || $submission->getAttribute('track') !== Release::TRACK_PRODUCTION
            || !empty($this->external($submission)['versionId']);
    }

    private function committed(Document $submission): Document
    {
        $external = $this->external($submission);
        unset($external['lock']);

        $committed = $this->advance($submission, Step::Released, [
            'external' => [...$external, 'committed' => true],
            'submittedAt' => DateTime::now(),
        ]);
        $this->unlock($this->external($submission));

        return $committed;
    }

    private function reupload(Document $submission, \Throwable $error): Document
    {
        $external = $this->external($submission);
        unset($external['editId'], $external['expiryTimeSeconds'], $external['checkpoint'], $external['committed'], $external['lock'], $external['releasing']);

        $retried = $this->retry($submission, $error, [
            'step' => Step::Located->value,
            'external' => $external,
        ]);
        $this->unlock($this->external($submission));

        return $retried;
    }

    private static function isUnanswered(StoreException $error): bool
    {
        return \array_any(
            $error->getIssues(),
            static fn (Issue $issue): bool => $issue->code === self::ISSUE_ATTRIBUTE_REQUIRED && $issue->field === self::FIELD_ENCRYPTION,
        );
    }

    private function unanswered(Document $submission): Document
    {
        $submission = $this->transition($submission, Status::Pending, [
            'errorCode' => self::ERROR_COMPLIANCE,
            'errorMessage' => self::COMPLIANCE_MISSING,
            'attempt' => 0,
            'retryAt' => null,
        ]);
        $this->derive($submission);

        return $submission;
    }

    private function review(Document $submission, \Throwable $error): Document
    {
        $expiry = $this->external($submission)['expiryTimeSeconds'] ?? null;

        if (!\is_int($expiry) || $expiry <= \time()) {
            return $this->terminate($submission, Code::StoreReviewInProgress->value, $error->getMessage());
        }

        return $this->retry($submission, $error);
    }

    /**
     * @param array<string, mixed> $changes
     */
    private function retry(Document $submission, \Throwable $error, array $changes = []): Document
    {
        $attempt = (int) $submission->getAttribute('attempt', 0) + 1;
        $delay = self::backoff($attempt);

        if ($delay === null) {
            return $this->terminate(
                $submission,
                Exception::DISTRIBUTION_STORE_UNAVAILABLE,
                $error instanceof StoreException ? $error->getMessage() : 'The store could not be reached.',
            );
        }

        $external = $changes['external'] ?? $this->external($submission);
        unset($external['claim']);

        return $this->update($submission, [
            ...$changes,
            'external' => $external,
            'attempt' => $attempt,
            'retryAt' => DateTime::addSeconds(new \DateTime(), $delay),
        ]);
    }

    private function reject(Document $submission, string $code, string $message): Document
    {
        if ($code === Exception::DISTRIBUTION_CONNECTION_INVALID) {
            $connection = $this->connection($submission);

            if (!$connection->isEmpty()) {
                $this->dbForProject->updateDocument('distributionConnections', $connection->getId(), new Document([
                    'status' => ConnectionStatus::Invalid->value,
                    'error' => \mb_substr($message, 0, 4096),
                    'checkedAt' => DateTime::now(),
                ]));
            }
        }

        return $this->terminate($submission, $code, $message);
    }

    private function terminate(Document $submission, string $code, string $message): Document
    {
        $external = $this->external($submission);
        unset($external['claim'], $external['control'], $external['lock']);

        $failed = $this->transition($submission, Status::Failed, [
            'errorCode' => \mb_substr($code, 0, 64),
            'errorMessage' => \mb_substr($message, 0, 4096),
            'external' => $external,
        ]);
        $this->unlock($this->external($submission));
        $this->derive($failed);

        return $failed;
    }

    /**
     * @param array<string, mixed> $changes
     */
    private function advance(Document $submission, Step $step, array $changes = [], ?Status $status = null): Document
    {
        $changes = [...$changes, 'step' => $step->value, 'attempt' => 0, 'retryAt' => null];

        return $status === null ? $this->update($submission, $changes) : $this->transition($submission, $status, $changes);
    }

    /**
     * @param array<string, mixed> $changes
     */
    private function transition(Document $submission, Status $to, array $changes = []): Document
    {
        $from = Status::from((string) $submission->getAttribute('status', Status::Waiting->value));

        if ($from === $to || $from->canTransition($to)) {
            $changes['status'] = $to->value;
        }

        return $this->update($submission, $changes);
    }

    /**
     * @param array<string, mixed> $changes
     */
    private function update(Document $submission, array $changes): Document
    {
        $changes = \array_filter(
            $changes,
            static fn (mixed $value, string $key): bool => $submission->getAttribute($key) !== $value,
            ARRAY_FILTER_USE_BOTH,
        );

        if ($changes === []) {
            return $submission;
        }

        $updated = $this->dbForProject->updateDocument('distributionSubmissions', $submission->getId(), new Document($changes));
        $this->reschedule($submission, $updated);

        return $updated;
    }

    private function reschedule(Document $before, Document $after): void
    {
        $previous = self::interval((string) $before->getAttribute('status', ''), (float) $before->getAttribute('rollout', 1.0));
        $next = self::interval((string) $after->getAttribute('status', ''), (float) $after->getAttribute('rollout', 1.0));

        if ($previous === $next) {
            return;
        }

        if ($next === 0) {
            $this->schedules->stop($this->project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION, $after->getId());

            return;
        }

        $this->schedules->write($this->project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION, $after, $next);
    }

    /**
     * True only for the one caller whose write moved the release from the status it loaded, so concurrent
     * callers that derive the same change do not each announce it.
     */
    private function derive(Document $submission, ?Document $release = null): bool
    {
        $release ??= $this->releaseOf($submission);

        if ($release->isEmpty()) {
            return false;
        }

        $status = ReleaseStatus::derive(\array_values($this->dbForProject->find('distributionSubmissions', [
            Query::equal('releaseInternalId', [$release->getSequence()]),
            Query::select(['status', 'track', 'targetInternalId']),
            Query::limit(APP_LIMIT_SUBQUERY),
        ])));

        if ($status->value === $release->getAttribute('status')) {
            return false;
        }

        $changed = $this->dbForProject->updateDocuments('distributionReleases', new Document([
            'status' => $status->value,
        ]), [
            Query::equal('$id', [$release->getId()]),
            Query::equal('status', [(string) $release->getAttribute('status', '')]),
        ]) > 0;

        if (!$changed) {
            $this->dbForProject->updateDocument('distributionReleases', $release->getId(), new Document([
                'status' => $status->value,
            ]));
        }

        return $changed;
    }

    private function contended(Document $submission, Document $connection): bool
    {
        if (!Stores::isExclusive($connection)) {
            return false;
        }

        return self::isContended($this->dbForProject, $connection, $this->identifier($submission), $submission->getId());
    }

    /**
     * @template T
     * @param callable(): T $callback
     * @return T
     *
     * @throws Contention while another submission holds an edit
     */
    private function probe(Document $submission, Document $connection, callable $callback): mixed
    {
        if (!Stores::isExclusive($connection)) {
            return $callback();
        }

        return self::guard($this->dbForProject, $this->pools, $connection, $this->identifier($submission), $callback, $submission->getId());
    }

    /**
     * Keeps the claim of a Google edit alive while the edit stays open between ticks. Null while another
     * submission holds the claim.
     */
    private function keep(Document $submission, Document $connection): ?Document
    {
        $key = $this->claimKey($submission, $connection);

        if ($key === null) {
            return $submission;
        }

        $external = $this->external($submission);
        $held = self::lockOf($external);
        $lock = $this->hold($key, $held);

        if ($lock === null) {
            return null;
        }

        if ($lock === $held) {
            return $submission;
        }

        try {
            return $this->update($submission, ['external' => [...$external, 'lock' => $lock]]);
        } catch (\Throwable $error) {
            $this->unlock(['lock' => $lock]);

            throw $error;
        }
    }

    /**
     * Refreshes the claim the submission holds, or takes it after a crash or a lapse while no one else holds it.
     * A claim held under another key, of a service account or package the target no longer has, is let go.
     *
     * @param array{key: string, token: string}|null $held
     * @return array{key: string, token: string}|null null while another submission holds the claim or the lock pool cannot be reached
     */
    private function hold(string $key, ?array $held): ?array
    {
        $pools = $this->pools ?? throw new \LogicException('Submissions has no lock pool.');

        try {
            if ($held !== null && $held['key'] !== $key) {
                self::free($pools, $held['key'], $held['token']);
                $held = null;
            }

            if ($held !== null && self::refresh($pools, $key, $held['token'])) {
                return $held;
            }

            $token = self::acquire($pools, $key, self::HOLD);
        } catch (Contention) {
            return null;
        }

        return $token === null ? null : ['key' => $key, 'token' => $token];
    }

    /**
     * @throws Contention while the lock pool cannot be reached
     */
    private static function acquire(Group $pools, string $key, int $ttl): ?string
    {
        return self::redis($pools, static function (\Redis $redis) use ($key, $ttl): ?string {
            $lock = new Distributed($redis, $key, $ttl);

            return $lock->tryAcquire() ? $lock->token() : null;
        });
    }

    /**
     * Lets the claim go once its edit is closed in the database.
     *
     * @param array<string, mixed> $external
     */
    private function unlock(array $external): void
    {
        $lock = self::lockOf($external);

        if ($lock !== null && $this->pools !== null) {
            self::free($this->pools, $lock['key'], $lock['token']);
        }
    }

    /**
     * Frees the claim a submission being deleted holds on its Google edit, so another project of the same
     * service account and package is not kept waiting for the claim to lapse. Only the stored token is
     * released: a claim another submission took since stays held.
     */
    public static function unclaim(Group $pools, Document $submission): void
    {
        $external = $submission->getAttribute('external', []);
        $lock = \is_array($external) ? self::lockOf($external) : null;

        if ($lock !== null) {
            self::free($pools, $lock['key'], $lock['token']);
        }
    }

    private static function free(Group $pools, string $key, string $token): void
    {
        try {
            self::redis($pools, static function (\Redis $redis) use ($key, $token): void {
                (new Distributed($redis, $key))->adopt($token)->release();
            });
        } catch (\Exception) {
            // The edit is already closed in the database and the key expires on its own.
        }
    }

    /**
     * @template T
     * @param callable(\Redis): T $callback
     * @return T
     *
     * @throws Contention while the lock pool cannot be reached
     */
    private static function redis(Group $pools, callable $callback): mixed
    {
        $pool = $pools->get('lock');

        try {
            return $pool->use($callback);
        } catch (\RedisException $error) {
            throw new Contention($error->getMessage(), previous: $error);
        } catch (\Exception $error) {
            // Pool::pop() reports an exhausted pool with a plain \Exception.
            if (\get_class($error) !== \Exception::class) {
                throw $error;
            }

            throw new Contention($error->getMessage(), previous: $error);
        }
    }

    private function claimKey(Document $submission, Document $connection): ?string
    {
        if ($this->pools === null || !Stores::isExclusive($connection)) {
            return null;
        }

        return self::claimLock($connection, $this->identifier($submission));
    }

    private function identifier(Document $submission): string
    {
        $target = $this->dbForProject->getDocument('distributionTargets', (string) $submission->getAttribute('targetId', ''));

        return (string) $target->getAttribute('identifier', '');
    }

    private function connection(Document $submission): Document
    {
        $target = $this->dbForProject->getDocument('distributionTargets', (string) $submission->getAttribute('targetId', ''));
        $connectionId = (string) $target->getAttribute('connectionId', '');

        return $connectionId === '' ? new Document() : $this->dbForProject->getDocument('distributionConnections', $connectionId);
    }

    private function releaseNamed(Document $app, string $version): Document
    {
        return $this->dbForProject->findOne('distributionReleases', [
            Query::equal('appInternalId', [$app->getSequence()]),
            Query::equal('version', [$version]),
        ]);
    }

    private function draft(Document $app, string $version): ?Document
    {
        $releaseId = Id::unique();

        try {
            return $this->dbForProject->createDocument('distributionReleases', new Document([
                '$id' => $releaseId,
                'appId' => $app->getId(),
                'appInternalId' => $app->getSequence(),
                'version' => $version,
                'notes' => [],
                'status' => ReleaseStatus::Draft->value,
                'search' => \implode(' ', [$releaseId, $version]),
            ]));
        } catch (Duplicate) {
            return null;
        }
    }

    private static function versionOf(Document $artifact, Platform $platform): string
    {
        return (string) $artifact->getAttribute(self::versionAttribute($platform), '');
    }

    private static function versionAttribute(Platform $platform): string
    {
        return match ($platform) {
            Platform::Ios => 'buildNumber',
            Platform::Android => 'versionCode',
        };
    }

    private function releaseOf(Document $submission): Document
    {
        return $this->dbForProject->getDocument('distributionReleases', (string) $submission->getAttribute('releaseId', ''));
    }

    private function isLive(Document $submission): bool
    {
        return self::isActive((string) $submission->getAttribute('status', ''), (float) $submission->getAttribute('rollout', 1.0));
    }

    /**
     * @return array<string, mixed>
     */
    private function external(Document $submission): array
    {
        $external = $submission->getAttribute('external', []);

        return \is_array($external) ? $external : [];
    }

    /**
     * @return list<string>
     */
    private static function targets(Database $dbForProject, Document $connection, string $identifier): array
    {
        $targets = $dbForProject->find('distributionTargets', [
            Query::equal('identifier', [$identifier]),
            Query::equal('platform', [Platform::Android->value]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]);

        $connectionIds = \array_values(\array_unique(\array_filter(
            \array_map(static fn (Document $target): string => (string) $target->getAttribute('connectionId', ''), $targets),
            static fn (string $connectionId): bool => $connectionId !== '',
        )));

        if ($connectionIds === []) {
            return [];
        }

        $identity = Stores::identity($connection);
        $shared = [];

        foreach ($dbForProject->find('distributionConnections', [Query::equal('$id', $connectionIds), Query::limit(\count($connectionIds))]) as $other) {
            if (Stores::identity($other) === $identity) {
                $shared[$other->getId()] = true;
            }
        }

        return \array_values(\array_map(
            static fn (Document $target): string => (string) $target->getSequence(),
            \array_filter($targets, static fn (Document $target): bool => isset($shared[(string) $target->getAttribute('connectionId', '')])),
        ));
    }

    /**
     * @param array<string, mixed> $external
     */
    public static function isClaimed(array $external): bool
    {
        $expiresAt = $external['claim']['expiresAt'] ?? null;

        return \is_string($expiresAt) && new \DateTime($expiresAt) > new \DateTime();
    }

    /**
     * @param array<string, mixed> $external
     */
    public static function isEditing(array $external): bool
    {
        return !empty($external['checkpoint']) || (!empty($external['editId']) && ($external['committed'] ?? false) !== true);
    }
}

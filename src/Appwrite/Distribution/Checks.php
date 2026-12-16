<?php

namespace Appwrite\Distribution;

use Appwrite\Distribution\Artifact\Status as ArtifactStatus;
use Appwrite\Distribution\Check\Code;
use Appwrite\Distribution\Check\Severity;
use Appwrite\Distribution\Connection\Status as ConnectionStatus;
use Appwrite\Distribution\Runner\Platform as RunnerPlatform;
use Appwrite\Distribution\Signing\Status as SigningStatus;
use Appwrite\Distribution\Submission\Status as SubmissionStatus;
use Appwrite\Extend\Exception;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Distribution\Exception\Conflict;
use Utopia\Distribution\Exception\Invalid;
use Utopia\Distribution\Exception\NotFound;
use Utopia\Distribution\Exception\Unauthorized;
use Utopia\Distribution\Exception\Unavailable;
use Utopia\Distribution\Issue;
use Utopia\Distribution\Listing;
use Utopia\Distribution\Release;
use Utopia\Distribution\Store\Apple;

/**
 * Preflight for a target: whether its track, connection and store app, plus its signing
 * identity or, given an artifact, the artifact's readiness, identifier, signature, profile and
 * version, plus for production the store listing, would let a build or submission go through. A
 * track issue skips every store call, and a store app another submission or check holds is not called
 * but reported as busy. Store errors other than rejections (rate limits, outages, malformed requests) are
 * not issues and propagate to the caller, except while reading the Apple screenshot specifications.
 *
 * Given the project, a disabled REST API is reported, because the runner and callback routes refuse
 * it. Without an artifact a build is still to come, so an iOS target is also checked for an online
 * runner (given the platform database) and for the minimum Xcode. Store items no store API exposes
 * (privacy labels, data safety, export compliance) are warnings that need manual action.
 *
 * @phpstan-type CheckIssue array{code: string, severity: string, platform: string, field: string, message: string, remediation: string, manualActionRequired: bool}
 */
readonly class Checks
{
    public const int TARGET_SDK = 35;

    private const array CREDENTIAL_ISSUES = ['invalid_grant', 'UNAUTHENTICATED', 'authError', 'NOT_AUTHORIZED'];

    private const array SIGNING_UNUSABLE = [SigningStatus::Expired->value, SigningStatus::Revoked->value];

    private const int SIGNING_EXPIRY_WARNING = 604800;

    public const string GROUPS_REQUIRED = 'The testflight-external track needs at least one external beta group. Set configuration.betaGroups on the target to App Store Connect beta group IDs, separated by commas.';

    private const string WILDCARD = '*';

    private const string WILDCARD_SUFFIX = '.*';

    private const array UNREACHED = [
        Code::ConnectionUnauthorized->value,
        Code::ConnectionRoleInsufficient->value,
        Code::StoreAgreementRequired->value,
    ];

    private const array LISTING_REQUIRED = [
        'android' => [
            Listing::FIELD_NAME,
            Listing::FIELD_SHORT_DESCRIPTION,
            Listing::FIELD_DESCRIPTION,
        ],
        'ios' => [
            Listing::FIELD_NAME,
            Listing::FIELD_DESCRIPTION,
            Listing::FIELD_KEYWORDS,
            Listing::FIELD_SUPPORT_URL,
            Listing::FIELD_PRIVACY_URL,
        ],
    ];

    public const array LISTING_LIMITS = [
        Listing::FIELD_NAME => 30,
        Listing::FIELD_SUBTITLE => 30,
        Listing::FIELD_SHORT_DESCRIPTION => 80,
        Listing::FIELD_DESCRIPTION => 4000,
        Listing::FIELD_KEYWORDS => 100,
        Listing::FIELD_PROMOTIONAL_TEXT => 170,
    ];

    private const array LISTING_BYTES = [Listing::FIELD_KEYWORDS];

    public const array GOOGLE_IMAGES = [
        'icon' => ['width' => 512, 'height' => 512],
        'featureGraphic' => ['width' => 1024, 'height' => 500],
        'tvBanner' => ['width' => 1280, 'height' => 720],
    ];

    public const int GOOGLE_SCREENSHOT_MINIMUM = 320;

    public const int GOOGLE_SCREENSHOT_MAXIMUM = 3840;

    public const int GOOGLE_SCREENSHOT_RATIO = 2;

    public const array GOOGLE_REQUIRED = [
        'phoneScreenshots' => 2,
        'icon' => 1,
        'featureGraphic' => 1,
    ];

    private const string AI_UNATTESTED = 'aiGeneratedStateUnspecified';

    public const int XCODE_MINIMUM = 26;

    public const string PLAY_API_DISABLED = 'Enable the Google Play Android Developer API in the Google Cloud project of the service account.';

    private const array API_DISABLED_ISSUES = ['accessNotConfigured', 'SERVICE_DISABLED'];

    private const string FIELD_XCODE = 'configuration.xcode';

    private const string FIELD_ENCRYPTION = 'configuration.' . Stores::CONFIGURATION_ENCRYPTION;

    public function __construct(
        private Database $dbForProject,
        private Stores $stores,
        private ?Database $dbForPlatform = null,
        private ?Document $project = null,
    ) {
    }

    /**
     * @return array{ready: bool, issues: list<CheckIssue>}
     */
    public function run(Document $app, Document $target, string $track, ?Document $artifact = null, bool $store = true, bool $contended = false): array
    {
        $platform = (string) $target->getAttribute('platform', '');
        $issues = $this->track($target, $track, $platform);

        $connection = $this->connectionOf($target);
        \array_push($issues, ...$this->connection($connection, $platform));
        $reached = false;

        $unusable = $artifact === null ? [] : $this->usable($artifact, $target, $platform);
        $compared = $unusable === [] ? $artifact : null;

        if ($issues === [] && $store) {
            if ($contended || Submissions::isContended($this->dbForProject, $connection, (string) $target->getAttribute('identifier', ''))) {
                $issues[] = $this->busy($platform);
            } else {
                $issues = $this->store($connection, $target, $platform, $compared);
                $reached = !\array_any($issues, static fn (array $issue): bool => \in_array($issue['code'], self::UNREACHED, true));
            }
        }

        if ($artifact === null) {
            \array_push($issues, ...$this->signing($target, $platform));
        } elseif ($unusable !== []) {
            \array_push($issues, ...$unusable);
        } else {
            \array_push($issues, ...$this->artifact($artifact, $platform));
        }

        \array_push($issues, ...$this->api($platform));

        if ($artifact === null) {
            \array_push($issues, ...$this->capacity($target, $platform));
            \array_push($issues, ...$this->deployment($target, $platform));
        }

        \array_push($issues, ...$this->review($target, $track, $platform));
        \array_push($issues, ...$this->manual($target, $track, $platform));

        if ($track === Release::TRACK_PRODUCTION) {
            \array_push($issues, ...$this->listing($app, $connection, $platform, $reached));
        }

        return [
            'ready' => !\array_any($issues, static fn (array $issue): bool => $issue['severity'] === Severity::Error->value),
            'issues' => $issues,
        ];
    }

    /**
     * @return list<CheckIssue>
     */
    private function track(Document $target, string $track, string $platform): array
    {
        $tracks = Platform::tryFrom($platform) === null ? [] : $this->stores->tracks(Stores::provider(Platform::from($platform)));

        if (!\in_array($track, $tracks, true)) {
            return [$this->issue(
                Code::TrackInvalid,
                $platform,
                'track',
                "Track '{$track}' is not a valid track for {$platform}.",
                'Use one of: ' . \implode(', ', $tracks) . '.',
            )];
        }

        $configuration = $target->getAttribute('configuration', []);

        if (Stores::isMissingGroups($track, \is_array($configuration) ? $configuration : [])) {
            return [$this->issue(
                Code::TrackInvalid,
                $platform,
                'track',
                self::GROUPS_REQUIRED,
                'Set configuration.betaGroups on the target, or check the ' . Release::TRACK_TESTFLIGHT . ' track instead.',
            )];
        }

        return [];
    }

    /**
     * @return list<CheckIssue>
     */
    private function usable(Document $artifact, Document $target, string $platform): array
    {
        $status = (string) $artifact->getAttribute('status', '');

        if ($status !== ArtifactStatus::Ready->value) {
            return [$this->issue(
                Code::ArtifactNotReady,
                $platform,
                'artifactId',
                "Artifact '{$artifact->getId()}' is '{$status}'. Only a ready artifact can be submitted.",
                $status === ArtifactStatus::Invalid->value
                    ? 'Fix the problem the artifact reports, then upload or build it again.'
                    : 'Wait until the artifact is ready, then run the check again.',
            )];
        }

        $identifier = (string) $target->getAttribute('identifier', '');

        if ($artifact->getAttribute('platform') !== $platform || $artifact->getAttribute('identifier') !== $identifier) {
            return [$this->issue(
                Code::ArtifactIdentifierMismatch,
                $platform,
                'artifactId',
                "Artifact '{$artifact->getId()}' was built for '{$artifact->getAttribute('identifier')}' on {$artifact->getAttribute('platform')}, but the target ships '{$identifier}' on {$platform}.",
                'Use an artifact built for the platform and identifier of the target.',
            )];
        }

        return [];
    }

    /**
     * @return list<CheckIssue>
     */
    private function connection(Document $connection, string $platform): array
    {
        if ($connection->isEmpty()) {
            return [$this->issue(
                Code::ConnectionMissing,
                $platform,
                'connectionId',
                'The target has no store connection.',
                'Connect an App Store Connect or Google Play account and set it as the connection of the target.',
            )];
        }

        if ($connection->getAttribute('status') === ConnectionStatus::Invalid->value) {
            return [$this->issue(
                Code::ConnectionUnauthorized,
                $platform,
                'connectionId',
                \trim('The store rejected the credentials of the connection. ' . $connection->getAttribute('error', '')),
                'Update the connection with a valid key.',
            )];
        }

        return [];
    }

    /**
     * @return list<CheckIssue>
     */
    private function store(Document $connection, Document $target, string $platform, ?Document $artifact): array
    {
        $identifier = (string) $target->getAttribute('identifier', '');
        $build = $artifact === null ? '' : $this->build($artifact);

        try {
            $adapter = $this->stores->connection($connection);

            if (!\ctype_digit($build)) {
                $adapter->app($identifier);

                return [];
            }

            $latest = $adapter->latestVersionCode($identifier);
        } catch (Exception $exception) {
            if ($exception->getType() !== Exception::DISTRIBUTION_CONNECTION_INVALID) {
                throw $exception;
            }

            return [$this->issue(Code::ConnectionUnauthorized, $platform, 'connectionId', $exception->getMessage(), 'Update the connection with a valid key.')];
        } catch (NotFound $notFound) {
            return [$this->missing($identifier, $platform, $notFound)];
        } catch (Unauthorized $unauthorized) {
            return [$this->unauthorized($unauthorized, $platform)];
        }

        if ($latest < (int) $build || ($artifact !== null && Submissions::isPromotion($this->dbForProject, $connection, $artifact))) {
            return [];
        }

        return [$this->issue(
            Code::VersionNotIncreasing,
            $platform,
            $platform === Platform::Ios->value ? 'buildNumber' : 'versionCode',
            "Build {$build} is not higher than {$latest}, the highest build the store already has.",
            'Build again with a higher version code or build number.',
        )];
    }

    /**
     * @return list<CheckIssue>
     */
    private function artifact(Document $artifact, string $platform): array
    {
        $issues = [];

        if ($artifact->getAttribute('signed') !== true) {
            $issues[] = $this->issue(
                Code::SigningMissing,
                $platform,
                'artifactId',
                'The artifact is not signed.',
                $platform === Platform::Ios->value
                    ? 'Upload an archive signed with a distribution certificate and provisioning profile, or build it with the signing identity of the target.'
                    : 'Set a signing identity on the target and build again, or upload a bundle signed with your upload key.',
            );
        }

        $manifest = $artifact->getAttribute('manifest', []);
        $targetSdk = \is_array($manifest) ? ($manifest['targetSdk'] ?? null) : null;

        if ($platform === Platform::Android->value && \is_int($targetSdk) && $targetSdk < self::TARGET_SDK) {
            $issues[] = $this->issue(
                Code::TargetSdkTooLow,
                $platform,
                'targetSdk',
                "The artifact targets API level {$targetSdk}; Google Play requires API level " . self::TARGET_SDK . ' or higher.',
                'Raise targetSdkVersion to ' . self::TARGET_SDK . ' or higher and build again.',
            );
        }

        $profileExpiresAt = $this->expiry(\is_array($manifest) ? ($manifest['profileExpiresAt'] ?? null) : null);

        if ($platform === Platform::Ios->value && $profileExpiresAt !== null) {
            \array_push($issues, ...$this->profile($profileExpiresAt, $platform));
        }

        return $issues;
    }

    /**
     * @return list<CheckIssue>
     */
    private function profile(\DateTimeImmutable $expiresAt, string $platform): array
    {
        $now = new \DateTimeImmutable();

        if ($expiresAt <= $now) {
            return [$this->issue(
                Code::SigningExpired,
                $platform,
                'profileExpiresAt',
                'The provisioning profile of the artifact expired on ' . $expiresAt->format(\DATE_ATOM) . '.',
                'Renew the provisioning profile, then build or upload the archive again.',
            )];
        }

        if ($expiresAt->getTimestamp() - $now->getTimestamp() > self::SIGNING_EXPIRY_WARNING) {
            return [];
        }

        return [$this->issue(
            Code::SigningExpired,
            $platform,
            'profileExpiresAt',
            'The provisioning profile of the artifact expires on ' . $expiresAt->format(\DATE_ATOM) . '.',
            'Renew the provisioning profile before it expires.',
            severity: Severity::Warning,
        )];
    }

    /**
     * @return list<CheckIssue>
     */
    private function signing(Document $target, string $platform): array
    {
        $signingIdentityId = (string) $target->getAttribute('signingIdentityId', '');
        $signingIdentity = $signingIdentityId === ''
            ? new Document()
            : $this->dbForProject->getDocument('distributionSigningIdentities', $signingIdentityId);

        if ($signingIdentity->isEmpty()) {
            return [$this->issue(
                Code::SigningMissing,
                $platform,
                'signingIdentityId',
                'The target has no signing identity.',
                'Import a certificate or keystore, or generate a managed identity, and set it as the signing identity of the target.',
            )];
        }

        $issues = [];
        $status = (string) $signingIdentity->getAttribute('status', SigningStatus::Active->value);
        $expiresAt = $this->expiry($signingIdentity->getAttribute('expiresAt'));
        $now = new \DateTimeImmutable();

        if (\in_array($status, self::SIGNING_UNUSABLE, true) || ($expiresAt !== null && $expiresAt <= $now)) {
            $issues[] = $this->issue(
                Code::SigningExpired,
                $platform,
                'signingIdentityId',
                $status === SigningStatus::Revoked->value ? 'The signing identity was revoked.' : 'The signing identity expired.',
                'Import a new certificate or keystore, or generate a managed identity.',
            );
        } elseif ($status === SigningStatus::Expiring->value || ($expiresAt !== null && $expiresAt->getTimestamp() - $now->getTimestamp() <= self::SIGNING_EXPIRY_WARNING)) {
            $issues[] = $this->issue(
                Code::SigningExpired,
                $platform,
                'signingIdentityId',
                'The signing identity expires ' . ($expiresAt === null ? 'soon' : 'on ' . $expiresAt->format(\DATE_ATOM)) . '.',
                'Rotate the signing identity before it expires.',
                severity: Severity::Warning,
            );
        }

        $identifier = (string) $target->getAttribute('identifier', '');
        $identifiers = $signingIdentity->getAttribute('identifiers', []);

        if (\is_array($identifiers) && $identifiers !== [] && !\array_any($identifiers, static fn (mixed $pattern): bool => \is_string($pattern) && self::covers($pattern, $identifier))) {
            $issues[] = $this->issue(
                Code::SigningIdentifierMismatch,
                $platform,
                'identifier',
                "The signing identity does not cover '{$identifier}'.",
                'Use a signing identity whose provisioning profile covers the identifier of the target.',
            );
        }

        return $issues;
    }

    /**
     * @return list<CheckIssue>
     */
    private function listing(Document $app, Document $connection, string $platform, bool $store): array
    {
        $listings = $this->dbForProject->find('distributionListings', [
            Query::equal('appInternalId', [(string) $app->getSequence()]),
            Query::equal('platform', [$platform]),
            Query::orderAsc('$sequence'),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]);

        if ($listings === []) {
            return [$this->issue(
                Code::ListingFieldMissing,
                $platform,
                'locale',
                "The app has no {$platform} store listing, so the store keeps the listing it already has.",
                'Create a store listing for each locale the app ships in, or keep the listing up to date in the store console.',
                severity: Severity::Warning,
            )];
        }

        $issues = [];

        foreach ($listings as $listing) {
            \array_push($issues, ...$this->fields($listing, $platform));
        }

        \array_push($issues, ...match (Platform::tryFrom($platform)) {
            Platform::Android => $this->images($listings, $platform),
            Platform::Ios => $this->placements($listings, $connection, $platform, $store),
            null => [],
        });

        return $issues;
    }

    /**
     * @return list<CheckIssue>
     */
    private function fields(Document $listing, string $platform): array
    {
        $locale = (string) $listing->getAttribute('locale', '');
        $fields = $listing->getAttribute('fields', []);
        $fields = \is_array($fields) ? $fields : [];
        $issues = [];

        foreach (self::LISTING_REQUIRED[$platform] ?? [] as $field) {
            $value = $fields[$field] ?? '';

            if (!\is_string($value) || \trim($value) === '') {
                $issues[] = $this->issue(
                    Code::ListingFieldMissing,
                    $platform,
                    "fields.{$field}",
                    "The {$locale} listing has no {$field}.",
                    "Set {$field} on the {$locale} listing, or keep it up to date in the store console.",
                    severity: Severity::Warning,
                );
            }
        }

        foreach (self::LISTING_LIMITS as $field => $limit) {
            $value = $fields[$field] ?? null;

            if (!\is_string($value)) {
                continue;
            }

            $bytes = \in_array($field, self::LISTING_BYTES, true);
            $length = $bytes ? \strlen($value) : \mb_strlen($value);
            $unit = $bytes ? 'bytes' : 'characters';

            if ($length > $limit) {
                $issues[] = $this->issue(
                    Code::ListingFieldInvalid,
                    $platform,
                    "fields.{$field}",
                    "The {$field} of the {$locale} listing is {$length} {$unit} long; the store allows at most {$limit}.",
                    "Shorten {$field} on the {$locale} listing to at most {$limit} {$unit}.",
                );
            }
        }

        return $issues;
    }

    /**
     * Google Play graphic assets: fixed sizes for single images, a size range and aspect limit for screenshots,
     * the images a listing needs before it can be published, and the AI-generated attestation of each image.
     *
     * @param list<Document> $listings
     * @return list<CheckIssue>
     */
    private function images(array $listings, string $platform): array
    {
        $issues = [];
        $most = [];

        foreach ($listings as $listing) {
            $locale = (string) $listing->getAttribute('locale', '');
            $counts = [];

            foreach (self::screenshotsOf($listing) as $screenshot) {
                $id = (string) ($screenshot['$id'] ?? '');
                $set = (string) ($screenshot['set'] ?? '');
                $width = (int) ($screenshot['width'] ?? 0);
                $height = (int) ($screenshot['height'] ?? 0);
                $counts[$set] = ($counts[$set] ?? 0) + 1;

                if (!self::fits($set, $width, $height)) {
                    $issues[] = $this->issue(
                        Code::ScreenshotDimensionsInvalid,
                        $platform,
                        "screenshots.{$id}",
                        "Image {$id} in the {$set} set of the {$locale} listing is {$width}x{$height}; " . self::requirement($set) . '.',
                        'Delete the image and upload one that meets the Google Play requirement.',
                    );
                }

                if (($screenshot['aiGeneratedState'] ?? null) === self::AI_UNATTESTED) {
                    $issues[] = $this->issue(
                        Code::ListingFieldMissing,
                        $platform,
                        "screenshots.{$id}.aiGeneratedState",
                        "Image {$id} of the {$locale} listing does not say whether it was generated by AI, which Google Play asks for each image.",
                        'Delete the image and upload it again with aiGeneratedState set to whether it was generated by AI.',
                        severity: Severity::Warning,
                    );
                }
            }

            foreach ($counts as $set => $count) {
                $most[$set] = \max($most[$set] ?? 0, $count);
            }
        }

        foreach (self::GOOGLE_REQUIRED as $set => $minimum) {
            if (($most[$set] ?? 0) < $minimum) {
                $issues[] = $this->issue(
                    Code::ListingFieldMissing,
                    $platform,
                    'screenshots',
                    "No listing has {$minimum} or more images in the {$set} set, which Google Play needs to publish the app.",
                    'Upload them to the listing of the default language, or keep them up to date in Play Console.',
                    severity: Severity::Warning,
                );
            }
        }

        return $issues;
    }

    /**
     * Apple screenshot placement groups and sizes, read from App Store Connect at run time because Apple
     * publishes them as reference data rather than a fixed list. Screenshots stay unchecked when that read
     * fails or lists no screenshot group, and sizes stay unchecked for a group that lists no exact size.
     *
     * @param list<Document> $listings
     * @return list<CheckIssue>
     */
    private function placements(array $listings, Document $connection, string $platform, bool $store): array
    {
        $screenshots = [];

        foreach ($listings as $listing) {
            foreach (self::screenshotsOf($listing) as $screenshot) {
                $screenshots[] = ['locale' => (string) $listing->getAttribute('locale', ''), ...$screenshot];
            }
        }

        if ($screenshots === []) {
            return [$this->issue(
                Code::ListingFieldMissing,
                $platform,
                'screenshots',
                'No iOS listing has screenshots, so App Store Connect keeps the screenshots it already has.',
                'Upload screenshots to the listing of the primary language, or keep them up to date in App Store Connect.',
                severity: Severity::Warning,
            )];
        }

        $adapter = $store ? $this->stores->connection($connection) : null;

        if (!$adapter instanceof Apple) {
            return [];
        }

        try {
            $specifications = $adapter->specifications();
        } catch (Conflict|Invalid|NotFound|Unauthorized|Unavailable) {
            return [];
        }

        if ($specifications->isEmpty()) {
            return [];
        }

        $issues = [];

        foreach ($screenshots as $screenshot) {
            $id = (string) ($screenshot['$id'] ?? '');
            $set = (string) ($screenshot['set'] ?? '');
            $width = (int) ($screenshot['width'] ?? 0);
            $height = (int) ($screenshot['height'] ?? 0);

            if (!$specifications->isGroup($set)) {
                $issues[] = $this->issue(
                    Code::ScreenshotSetInvalid,
                    $platform,
                    "screenshots.{$id}.set",
                    "Screenshot {$id} of the {$screenshot['locale']} listing is in '{$set}', which App Store Connect does not list as a screenshot placement group.",
                    'Delete the screenshot and upload it again to a placement group App Store Connect lists for screenshots.',
                );

                continue;
            }

            $dimensions = $specifications->dimensions($set);

            if ($dimensions === [] || \array_any($dimensions, static fn (array $size): bool => self::matches($size, $width, $height))) {
                continue;
            }

            $accepted = \implode(', ', \array_map(static fn (array $size): string => "{$size['width']}x{$size['height']}", $dimensions));

            $issues[] = $this->issue(
                Code::ScreenshotDimensionsInvalid,
                $platform,
                "screenshots.{$id}",
                "Screenshot {$id} of the {$screenshot['locale']} listing is {$width}x{$height}; App Store Connect accepts {$accepted} in {$set}.",
                'Delete the screenshot and upload one at a size App Store Connect accepts for its placement group.',
            );
        }

        return $issues;
    }

    /**
     * @return list<CheckIssue>
     */
    private function api(string $platform): array
    {
        $apis = $this->project?->getAttribute('apis', []);

        if (!\is_array($apis) || ($apis['rest'] ?? true) !== false) {
            return [];
        }

        return [$this->issue(
            Code::RestApiDisabled,
            $platform,
            '',
            'The REST API of the project is disabled, so the store webhooks and the build and runner callbacks are refused.',
            'Enable the REST API in the settings of the project.',
        )];
    }

    /**
     * @return list<CheckIssue>
     */
    private function capacity(Document $target, string $platform): array
    {
        $dbForPlatform = $this->dbForPlatform;

        if ($platform !== Platform::Ios->value || $dbForPlatform === null) {
            return [];
        }

        $labels = Leases::labels($target);
        $runners = new Runners($dbForPlatform);

        if ($dbForPlatform->getAuthorization()->skip(fn (): bool => $runners->isAvailable(RunnerPlatform::Macos, $labels, \time()))) {
            return [];
        }

        if ($labels === []) {
            return [$this->issue(
                Code::RunnerUnavailable,
                $platform,
                '',
                'No macOS runner is online to build iOS apps.',
                'Enrol a macOS runner and start it.',
            )];
        }

        return [$this->issue(
            Code::RunnerUnavailable,
            $platform,
            self::FIELD_XCODE,
            'No online macOS runner has the label ' . \implode(', ', $labels) . '.',
            'Start a runner with that label, or set configuration.xcode on the target to the Xcode version of an online runner.',
        )];
    }

    /**
     * @return list<CheckIssue>
     */
    private function deployment(Document $target, string $platform): array
    {
        $xcode = $this->configuration($target)['xcode'] ?? null;

        if ($platform !== Platform::Ios->value || !\is_string($xcode)) {
            return [];
        }

        $major = \explode('.', $xcode, 2)[0];

        if (!\ctype_digit($major) || (int) $major >= self::XCODE_MINIMUM) {
            return [];
        }

        return [$this->issue(
            Code::DeploymentTargetTooLow,
            $platform,
            self::FIELD_XCODE,
            "The target builds with Xcode {$xcode}; App Store Connect accepts only apps built with Xcode " . self::XCODE_MINIMUM . ' or later.',
            'Set configuration.xcode on the target to ' . self::XCODE_MINIMUM . ' or later, and run a runner with that Xcode.',
        )];
    }

    /**
     * @return list<CheckIssue>
     */
    private function review(Document $target, string $track, string $platform): array
    {
        $targetInternalId = (string) $target->getSequence();

        if ($targetInternalId === '' || ($platform === Platform::Ios->value && $track !== Release::TRACK_PRODUCTION)) {
            return [];
        }

        $reviewing = $this->dbForProject->count('distributionSubmissions', [
            Query::equal('targetInternalId', [$targetInternalId]),
            Query::equal('track', [$track]),
            Query::equal('status', [SubmissionStatus::Reviewing->value]),
        ], 1);

        if ($reviewing === 0) {
            return [];
        }

        return [$this->issue(
            Code::StoreReviewInProgress,
            $platform,
            'track',
            "Another submission of the target is in review on the {$track} track.",
            'Wait for the review to finish, or cancel the submission in review, before submitting again.',
            severity: Severity::Warning,
        )];
    }

    /**
     * @return list<CheckIssue>
     */
    private function manual(Document $target, string $track, string $platform): array
    {
        $issues = [];
        $production = $track === Release::TRACK_PRODUCTION;

        if ($production && $platform === Platform::Ios->value) {
            $issues[] = $this->issue(
                Code::PrivacyLabelsMissing,
                $platform,
                '',
                'App Store Connect does not expose the App Privacy answers of the app, so they cannot be checked.',
                'Complete the App Privacy section of the app in App Store Connect before submitting for review.',
                severity: Severity::Warning,
                manual: true,
            );
        }

        if ($production && $platform === Platform::Android->value) {
            $issues[] = $this->issue(
                Code::DataSafetyMissing,
                $platform,
                '',
                'Google Play does not expose the Data safety form of the app, so it cannot be checked.',
                'Complete the Data safety form under App content in Play Console before releasing to production.',
                severity: Severity::Warning,
                manual: true,
            );
        }

        if ($platform === Platform::Ios->value && !\array_key_exists(Stores::CONFIGURATION_ENCRYPTION, $this->configuration($target))) {
            $issues[] = $this->issue(
                Code::ExportComplianceMissing,
                $platform,
                self::FIELD_ENCRYPTION,
                'The target does not say whether the app uses non-exempt encryption, so App Store Connect asks for export compliance on every build.',
                'Set configuration.usesNonExemptEncryption to false on the target when the app uses no non-exempt encryption, or answer export compliance for each build in App Store Connect.',
                severity: Severity::Warning,
                manual: true,
            );
        }

        return $issues;
    }

    /**
     * @return CheckIssue
     */
    private function unauthorized(Unauthorized $unauthorized, string $platform): array
    {
        $issues = $unauthorized->getIssues();
        $codes = \array_map(static fn (Issue $issue): string => $issue->code, $issues);

        if ($unauthorized->isCredential() || \array_intersect(self::CREDENTIAL_ISSUES, $codes) !== []) {
            return $this->issue(Code::ConnectionUnauthorized, $platform, 'connectionId', $unauthorized->getMessage(), 'Update the connection with a valid key.');
        }

        if (\array_intersect(self::API_DISABLED_ISSUES, $codes) !== []) {
            return $this->issue(Code::ConnectionRoleInsufficient, $platform, 'connectionId', $unauthorized->getMessage(), self::PLAY_API_DISABLED, manual: true);
        }

        if (\array_any($issues, static fn (Issue $issue): bool => $issue->manual)) {
            return $this->issue(
                Code::StoreAgreementRequired,
                $platform,
                'connectionId',
                $unauthorized->getMessage(),
                'Accept the latest agreements in the store console.',
                manual: true,
            );
        }

        return $this->issue(
            Code::ConnectionRoleInsufficient,
            $platform,
            'connectionId',
            $unauthorized->getMessage(),
            'Grant the key of the connection a role that can manage the app and its releases in the store console.',
            manual: true,
        );
    }

    /**
     * @return CheckIssue
     */
    private function busy(string $platform): array
    {
        return $this->issue(
            Code::StoreBusy,
            $platform,
            '',
            'Another submission or check is calling the store app of this connection, so the store was not checked.',
            'Run the check again once the other submission or check has finished its store call or closed its edit.',
            severity: Severity::Warning,
        );
    }

    /**
     * @return CheckIssue
     */
    private function missing(string $identifier, string $platform, NotFound $notFound): array
    {
        return $this->issue(
            Code::StoreAppMissing,
            $platform,
            'identifier',
            "The store has no app for '{$identifier}'. " . $notFound->getMessage(),
            'Create the app in the store console with the identifier of the target.',
            manual: true,
        );
    }

    /**
     * @return CheckIssue
     */
    private function issue(Code $code, string $platform, string $field, string $message, string $remediation, Severity $severity = Severity::Error, bool $manual = false): array
    {
        return [
            'code' => $code->value,
            'severity' => $severity->value,
            'platform' => $platform,
            'field' => $field,
            'message' => $message,
            'remediation' => $remediation,
            'manualActionRequired' => $manual,
        ];
    }

    /**
     * @return array<array-key, mixed>
     */
    private function configuration(Document $target): array
    {
        $configuration = $target->getAttribute('configuration', []);

        return \is_array($configuration) ? $configuration : [];
    }

    private function connectionOf(Document $target): Document
    {
        $connectionId = (string) $target->getAttribute('connectionId', '');

        return $connectionId === '' ? new Document() : $this->dbForProject->getDocument('distributionConnections', $connectionId);
    }

    private function expiry(mixed $value): ?\DateTimeImmutable
    {
        if (!\is_string($value) || $value === '') {
            return null;
        }

        try {
            return new \DateTimeImmutable($value);
        } catch (\Exception) {
            return null;
        }
    }

    private function build(Document $artifact): string
    {
        return match (Platform::tryFrom((string) $artifact->getAttribute('platform', ''))) {
            Platform::Android => (string) $artifact->getAttribute('versionCode', ''),
            Platform::Ios => (string) $artifact->getAttribute('buildNumber', ''),
            null => '',
        };
    }

    /**
     * @return list<array<string, mixed>>
     */
    private static function screenshotsOf(Document $listing): array
    {
        $screenshots = $listing->getAttribute('screenshots', []);

        return \array_values(\array_map(
            static fn (mixed $screenshot): array => $screenshot instanceof Document ? $screenshot->getArrayCopy() : (\is_array($screenshot) ? $screenshot : []),
            \is_array($screenshots) ? $screenshots : [],
        ));
    }

    /**
     * @param array{width: int, height: int} $size
     */
    private static function matches(array $size, int $width, int $height): bool
    {
        return ($size['width'] === $width && $size['height'] === $height)
            || ($size['width'] === $height && $size['height'] === $width);
    }

    private static function fits(string $set, int $width, int $height): bool
    {
        $image = self::GOOGLE_IMAGES[$set] ?? null;

        if ($image !== null) {
            return $width === $image['width'] && $height === $image['height'];
        }

        $short = \min($width, $height);
        $long = \max($width, $height);

        return $short >= self::GOOGLE_SCREENSHOT_MINIMUM
            && $long <= self::GOOGLE_SCREENSHOT_MAXIMUM
            && $long <= $short * self::GOOGLE_SCREENSHOT_RATIO;
    }

    private static function requirement(string $set): string
    {
        $image = self::GOOGLE_IMAGES[$set] ?? null;

        if ($image !== null) {
            return "Google Play needs {$image['width']}x{$image['height']}";
        }

        return 'Google Play needs ' . self::GOOGLE_SCREENSHOT_MINIMUM . ' to ' . self::GOOGLE_SCREENSHOT_MAXIMUM . ' pixels on each side, with the long side at most ' . self::GOOGLE_SCREENSHOT_RATIO . ' times the short side';
    }

    private static function covers(string $pattern, string $identifier): bool
    {
        if ($pattern === self::WILDCARD || $pattern === $identifier) {
            return true;
        }

        return \str_ends_with($pattern, self::WILDCARD_SUFFIX)
            && \str_starts_with($identifier, \substr($pattern, 0, -\strlen(self::WILDCARD)));
    }
}

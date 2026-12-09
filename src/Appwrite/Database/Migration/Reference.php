<?php

namespace Appwrite\Database\Migration;

/**
 * User collections are never covered: their `userInternalId` is the user's data, not a reference.
 */
final readonly class Reference
{
    private const string SUFFIX = 'InternalId';

    private const string DATABASE = 'database_{sequence}';

    private const string BUCKET = 'bucket_{sequence}';

    private const array DATABASE_TYPES = [
        'database' => 'databases',
        'legacy' => 'databases',
        'tablesdb' => 'databases',
        'documentsdb' => 'databases',
        'vectorsdb' => 'databases',
    ];

    /**
     * @var array<string, array<string, string>> collection => attribute => target collection
     */
    private const array TARGETS = [
        self::DATABASE => ['databaseInternalId' => 'databases'],
        self::BUCKET => ['bucketInternalId' => 'buckets'],
        'attributes' => ['databaseInternalId' => 'databases'],
        'indexes' => ['databaseInternalId' => 'databases'],
        'functions' => [
            'deploymentInternalId' => 'deployments',
            'latestDeploymentInternalId' => 'deployments',
        ],
        'sites' => [
            'deploymentInternalId' => 'deployments',
            'latestDeploymentInternalId' => 'deployments',
        ],
        'tokens' => ['userInternalId' => 'users'],
        'authenticators' => ['userInternalId' => 'users'],
        'challenges' => ['userInternalId' => 'users'],
        'sessions' => [
            'userInternalId' => 'users',
            'deviceInternalId' => 'devices',
        ],
        'devices' => ['activeSessionInternalId' => 'sessions'],
        'identities' => ['userInternalId' => 'users'],
        'presenceLogs' => ['userInternalId' => 'users'],
        'memberships' => [
            'userInternalId' => 'users',
            'teamInternalId' => 'teams',
        ],
        'pushLedger' => ['messageInternalId' => 'messages'],
        'subscribers' => [
            'targetInternalId' => 'targets',
            'userInternalId' => 'users',
            'topicInternalId' => 'topics',
        ],
        'targets' => [
            'userInternalId' => 'users',
            'sessionInternalId' => 'sessions',
            'providerInternalId' => 'providers',
        ],
        'videos' => ['bucketInternalId' => 'buckets'],
        'videosTimelines' => ['videoInternalId' => 'videos'],
        'videosRenditions' => [
            'videoInternalId' => 'videos',
            'profileInternalId' => 'videosProfiles',
        ],
        'videosRenditionsSegments' => ['renditionInternalId' => 'videosRenditions'],
        'videosCaptions' => [
            'videoInternalId' => 'videos',
            'bucketInternalId' => 'buckets',
        ],
        'videosCaptionsSegments' => ['captionInternalId' => 'videosCaptions'],
        'reviewFindings' => ['reviewInternalId' => 'reviews'],
        'reviewEvents' => ['reviewInternalId' => 'reviews'],
    ];

    /**
     * Writers spell types differently per collection, and a null target keeps its sequence or names no row.
     *
     * @var array<string, array<string, array<string, ?string>>> collection => attribute => type => target collection
     */
    private const array POLYMORPHIC = [
        'deployments' => [
            'resourceInternalId' => [
                'functions' => 'functions',
                'sites' => 'sites',
            ],
        ],
        'reviewUsage' => [
            'resourceInternalId' => [
                'reviews' => 'reviews',
                'reviewChats' => 'reviewChats',
            ],
        ],
        'variables' => [
            'resourceInternalId' => [
                'function' => 'functions',
                'site' => 'sites',
                'project' => null,
            ],
        ],
        'migrations' => [
            'resourceInternalId' => [
                ...self::DATABASE_TYPES,
                'collection' => null,
                'table' => null,
                'bucket' => 'buckets',
            ],
            'parentResourceInternalId' => self::DATABASE_TYPES,
            'destinationResourceInternalId' => self::DATABASE_TYPES,
        ],
    ];

    /**
     * @var array<string, array<string>> collection => attributes naming console rows
     */
    private const array PLATFORM = [
        'functions' => ['installationInternalId', 'repositoryInternalId', 'scheduleInternalId'],
        'sites' => ['installationInternalId', 'repositoryInternalId'],
        'deployments' => ['installationInternalId', 'repositoryInternalId'],
        'identities' => ['installationInternalId'],
        'messages' => ['scheduleInternalId'],
        'reviews' => ['repositoryInternalId'],
        'reviewLearnings' => ['repositoryInternalId'],
        'reviewChats' => ['repositoryInternalId'],
    ];

    /**
     * @var array<string, array<string>> collection => attributes the scope rewrites while copying
     */
    private const array TRANSLATED = [
        'attributes' => ['collectionInternalId'],
        'indexes' => ['collectionInternalId'],
        'resourceTokens' => ['resourceInternalId'],
        'transactionLogs' => ['transactionInternalId', 'databaseInternalId', 'collectionInternalId'],
        'pushLedger' => ['topicInternalId'],
    ];

    /**
     * @var array<string, array<string>> collection => attributes naming a row of a tenant-exclusive table
     */
    private const array PRESERVED = [
        'videos' => ['fileInternalId'],
        'videosCaptions' => ['fileInternalId'],
    ];

    /**
     * @var array<string, array<string>> collection => attributes naming a row of a retired collection
     */
    private const array RETIRED = [
        'deployments' => ['buildInternalId'],
    ];

    /**
     * @param array<string, ?string> $types type value => target collection
     */
    private function __construct(
        public string $internalIdColumn,
        public string $idColumn,
        public ?string $targetCollection,
        public ?string $typeColumn,
        public array $types = [],
    ) {
    }

    public function isPolymorphic(): bool
    {
        return $this->typeColumn !== null;
    }

    public function knows(string $type): bool
    {
        return \array_key_exists($type, $this->types);
    }

    public function target(string $type): ?string
    {
        return $this->types[$type] ?? null;
    }

    /**
     * @param array<string> $attributes
     * @param array<string> $system
     * @return list<Reference>
     */
    public static function derive(string $collection, array $attributes, array $system): array
    {
        $key = self::key($collection, $system);
        if ($key === null) {
            return [];
        }

        $present = \array_flip($attributes);
        $references = [];

        foreach (self::TARGETS[$key] ?? [] as $attribute => $target) {
            $idColumn = self::sibling($attribute, 'Id');
            if (isset($present[$attribute], $present[$idColumn])) {
                $references[] = new self($attribute, $idColumn, $target, null);
            }
        }

        foreach (self::POLYMORPHIC[$key] ?? [] as $attribute => $types) {
            $idColumn = self::sibling($attribute, 'Id');
            $typeColumn = self::sibling($attribute, 'Type');
            if (isset($present[$attribute], $present[$idColumn], $present[$typeColumn])) {
                $references[] = new self($attribute, $idColumn, null, $typeColumn, $types);
            }
        }

        return $references;
    }

    /**
     * Must stay empty for every real schema: a hit is a reference that would silently keep
     * its stale source sequence.
     *
     * @param array<string> $attributes
     * @param array<string> $system
     * @return list<string>
     */
    public static function unclassified(string $collection, array $attributes, array $system): array
    {
        $key = self::key($collection, $system);
        if ($key === null) {
            return [];
        }

        $classified = [
            ...\array_keys(self::TARGETS[$key] ?? []),
            ...\array_keys(self::POLYMORPHIC[$key] ?? []),
            ...self::PLATFORM[$key] ?? [],
            ...self::TRANSLATED[$key] ?? [],
            ...self::PRESERVED[$key] ?? [],
            ...self::RETIRED[$key] ?? [],
        ];

        return \array_values(\array_filter(
            $attributes,
            static fn (string $attribute): bool => \str_ends_with($attribute, self::SUFFIX)
                && !\in_array($attribute, $classified, true),
        ));
    }

    /**
     * @param array<string> $system
     */
    private static function key(string $collection, array $system): ?string
    {
        return match (CollectionKind::of($collection, $system)) {
            CollectionKind::System => $collection,
            CollectionKind::Database => self::DATABASE,
            CollectionKind::Bucket => self::BUCKET,
            default => null,
        };
    }

    private static function sibling(string $attribute, string $suffix): string
    {
        return \substr($attribute, 0, -\strlen(self::SUFFIX)) . $suffix;
    }
}

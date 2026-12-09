<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Document;

/**
 * A platform column that stores the sequence of a row in a project database.
 *
 * The platform database is never relocated, so these pointers keep naming the
 * source sequence after a project's rows are renumbered in the shared namespace.
 * Each is paired with the uid sibling that names the same row stably, and with the
 * platform column that scopes rows to one project. A null target is a type whose
 * row is not in the project database.
 */
final readonly class PlatformReference
{
    public const string PROJECT_ID = 'projectId';

    public const string PROJECT_INTERNAL_ID = 'projectInternalId';

    /**
     * @param string $project platform column holding the project's id or sequence
     * @param array<string, ?string> $types type value => project collection
     */
    private function __construct(
        public string $collection,
        public string $column,
        public string $idColumn,
        public string $project,
        public ?string $typeColumn = null,
        public ?string $target = null,
        public array $types = [],
    ) {
    }

    /**
     * @return list<PlatformReference>
     */
    public static function all(): array
    {
        $compute = [
            'function' => 'functions',
            'site' => 'sites',
        ];

        $insights = [
            RESOURCE_TYPE_DATABASES => 'databases',
            RESOURCE_TYPE_FUNCTIONS => 'functions',
            RESOURCE_TYPE_SITES => 'sites',
            RESOURCE_TYPE_BUCKETS => 'buckets',
            'tables' => null,
            'collections' => null,
            'columns' => null,
            'attributes' => null,
            'indexes' => null,
        ];

        return [
            new self('schedules', 'resourceInternalId', 'resourceId', self::PROJECT_ID, 'resourceType', types: [
                SCHEDULE_RESOURCE_TYPE_EXECUTION => null,
                SCHEDULE_RESOURCE_TYPE_FUNCTION => 'functions',
                SCHEDULE_RESOURCE_TYPE_MESSAGE => 'messages',
                SCHEDULE_RESOURCE_TYPE_MONITOR => null,
                SCHEDULE_RESOURCE_TYPE_ESCALATION => null,
            ]),
            new self('rules', 'deploymentInternalId', 'deploymentId', self::PROJECT_INTERNAL_ID, target: 'deployments'),
            new self('rules', 'deploymentResourceInternalId', 'deploymentResourceId', self::PROJECT_INTERNAL_ID, 'deploymentResourceType', types: $compute),
            new self('repositories', 'resourceInternalId', 'resourceId', self::PROJECT_INTERNAL_ID, 'resourceType', types: [
                ...$compute,
                RESOURCE_TYPE_REVIEWS => null,
            ]),
            new self('insights', 'resourceInternalId', 'resourceId', self::PROJECT_INTERNAL_ID, 'resourceType', types: $insights),
            new self('insights', 'parentResourceInternalId', 'parentResourceId', self::PROJECT_INTERNAL_ID, 'parentResourceType', types: $insights),
            new self('monitors', 'resourceInternalId', 'resourceId', self::PROJECT_INTERNAL_ID, 'resourceType', types: [
                'project' => null,
                'database' => 'databases',
                'bucket' => 'buckets',
                ...$compute,
            ]),
        ];
    }

    public function isPolymorphic(): bool
    {
        return $this->typeColumn !== null;
    }

    public function knows(string $type): bool
    {
        return \array_key_exists($type, $this->types);
    }

    /**
     * The project collection the pointer names for a type, or the fixed target of a
     * monomorphic pointer.
     */
    public function resolve(string $type): ?string
    {
        return $this->isPolymorphic() ? ($this->types[$type] ?? null) : $this->target;
    }

    /**
     * The value of {@see $project} that selects this project's rows.
     */
    public function scope(Document $project): string
    {
        return $this->project === self::PROJECT_INTERNAL_ID
            ? (string) $project->getSequence()
            : $project->getId();
    }
}

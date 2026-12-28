<?php

namespace Appwrite\Event\Message;

use Utopia\Database\Document;
use Utopia\Database\PermissionType;

final readonly class ProjectContext
{
    /**
     * @param list<string> $readPermissions
     */
    public function __construct(
        public string $id = '',
        public string $sequence = '',
        public string $teamId = '',
        public string $teamInternalId = '',
        public string $createdAt = '',
        public string $region = '',
        public string $database = '',
        public string $parentInternalId = '',
        public string $parentId = '',
        public string $environmentId = '',
        public array $readPermissions = [],
    ) {
    }

    public static function fromDocument(Document $project): self
    {
        return new self(
            id: $project->getId(),
            sequence: (string) $project->getSequence(),
            teamId: (string) $project->getAttribute('teamId', ''),
            teamInternalId: (string) $project->getAttribute('teamInternalId', ''),
            createdAt: (string) $project->getCreatedAt(),
            region: (string) $project->getAttribute('region', ''),
            database: (string) $project->getAttribute('database', ''),
            parentInternalId: (string) $project->getAttribute('parentInternalId', ''),
            parentId: (string) $project->getAttribute('parentId', ''),
            environmentId: (string) $project->getAttribute('environmentId', ''),
            readPermissions: \array_values(\array_filter(
                $project->getPermissionsByType(PermissionType::Read),
                'is_string',
            )),
        );
    }

    public static function fromArray(array $project): self
    {
        $readPermissions = \is_array($project['readPermissions'] ?? null)
            ? \array_values(\array_filter($project['readPermissions'], 'is_string'))
            : [];

        return new self(
            id: (string) ($project['$id'] ?? ''),
            sequence: (string) ($project['$sequence'] ?? ''),
            teamId: (string) ($project['teamId'] ?? ''),
            teamInternalId: (string) ($project['teamInternalId'] ?? ''),
            createdAt: (string) ($project['$createdAt'] ?? ''),
            region: (string) ($project['region'] ?? ''),
            database: (string) ($project['database'] ?? ''),
            parentInternalId: (string) ($project['parentInternalId'] ?? ''),
            parentId: (string) ($project['parentId'] ?? ''),
            environmentId: (string) ($project['environmentId'] ?? ''),
            readPermissions: $readPermissions,
        );
    }

    public function isEmpty(): bool
    {
        return $this->id === '';
    }

    public function isConsole(): bool
    {
        return $this->id === 'console';
    }

    public function toArray(): array
    {
        $data = \array_filter([
            '$id' => $this->id,
            '$sequence' => $this->sequence,
            'teamId' => $this->teamId,
            'teamInternalId' => $this->teamInternalId,
            '$createdAt' => $this->createdAt,
            'region' => $this->region,
            'database' => $this->database,
            'parentInternalId' => $this->parentInternalId,
            'parentId' => $this->parentId,
            'environmentId' => $this->environmentId,
        ], static fn (string $value): bool => $value !== '');

        if ($this->readPermissions !== []) {
            $data['readPermissions'] = $this->readPermissions;
        }

        return $data;
    }
}

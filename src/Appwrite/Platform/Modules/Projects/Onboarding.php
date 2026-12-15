<?php

namespace Appwrite\Platform\Modules\Projects;

use Appwrite\Locking\Lock;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;

/**
 * A project's onboarding stages, kept in its `onboarding` attribute by stage ID.
 */
final class Onboarding
{
    public function __construct(
        private readonly Database $dbForPlatform,
        private readonly Lock $lock,
    ) {
    }

    /**
     * The stage's stored row, or null while it is pending.
     *
     * @return array<string, mixed>|null
     */
    public static function row(Document $project, string $stageId): ?array
    {
        $byMethod = $project->getAttribute('onboarding', []);
        if (! \is_array($byMethod)) {
            return null;
        }

        return \is_array($byMethod[$stageId] ?? null) ? $byMethod[$stageId] : null;
    }

    /**
     * Mark the stage skipped, unless it is completed. A completed stage is never changed.
     *
     * The api shutdown hook completes stages under the same lock. Reading the stages again
     * inside it keeps a stage completed meanwhile (such as the app's first request,
     * `app.request`) from being overwritten by the caller's older copy of the project.
     *
     * @return array<string, mixed>|null the stage's row afterwards
     */
    public function skip(Document $project, string $stageId, string $actorType): ?array
    {
        $row = self::row($project, $stageId);
        if (($row['status'] ?? '') === ONBOARDING_STATUS_COMPLETED) {
            return $row;
        }

        return $this->lock->withKey(
            'lock:platform:' . $project->getSequence() . ':onboarding',
            function () use ($project, $stageId, $actorType): ?array {
                $project = $this->dbForPlatform->getDocument('projects', $project->getId());

                $row = self::row($project, $stageId);
                if (($row['status'] ?? '') === ONBOARDING_STATUS_COMPLETED) {
                    return $row;
                }

                $byMethod = $project->getAttribute('onboarding', []);
                if (! \is_array($byMethod)) {
                    $byMethod = [];
                }

                $byMethod[$stageId] = [
                    'status' => ONBOARDING_STATUS_SKIPPED,
                    'at' => DateTime::now(),
                    'actorType' => $actorType,
                ];

                $project = $this->dbForPlatform->skipFilters(
                    fn () => $this->dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                        'onboarding' => $byMethod,
                    ])),
                    APP_PROJECTS_SUBQUERIES
                );

                return self::row($project, $stageId);
            },
            target: 'projects',
        );
    }
}

<?php

namespace Appwrite\Platform\Modules\Projects\Http\Stages;

use Appwrite\Auth\Key;
use Appwrite\Extend\Exception;
use Appwrite\Locking\Lock;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;
use Utopia\Validator\Text;

class Update extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateStage';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/projects/:projectId/stages/:stageId')
            ->desc('Update stage')
            ->groups(['api', 'projects'])
            ->label('scope', 'stages.write')
            ->label('audits.event', 'stages.update')
            ->label('audits.resource', 'project/{request.projectId}')
            ->label('sdk', new Method(
                namespace: 'projects',
                group: 'stages',
                name: 'updateStage',
                description: '/docs/references/projects/update-stage.md',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_STAGE,
                    )
                ],
            ))
            ->param('projectId', '', new UID(), 'Project unique ID.')
            ->param('stageId', '', new Text(128), 'SDK method key (namespace.method).')
            ->param('skip', true, new Boolean(), 'Mark the stage as skipped.', true)
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('apiKey')
            ->inject('user')
            ->inject('mode')
            ->inject('lock')
            ->callback($this->action(...));
    }

    public function action(string $projectId, string $stageId, bool $skip, Response $response, Database $dbForPlatform, ?Key $apiKey, User $user, string $mode, Lock $lock): void
    {
        $project = $dbForPlatform->getDocument('projects', $projectId);

        if ($project->isEmpty()) {
            throw new Exception(Exception::PROJECT_NOT_FOUND);
        }

        $this->assertOnboardingMethod($stageId);

        $row = $this->stageRow($project, $stageId);

        if ($skip && ($row['status'] ?? '') !== ONBOARDING_STATUS_COMPLETED) {
            // The api shutdown hook completes stages under this lock. Reading the map again
            // inside it keeps a stage completed meanwhile (such as the app's first request,
            // `app.request`) from being overwritten by this request's older copy.
            $row = $lock->withKey(
                'lock:platform:' . $project->getSequence() . ':onboarding',
                function () use ($dbForPlatform, $projectId, $stageId, $apiKey, $user, $mode): ?array {
                    $project = $dbForPlatform->getDocument('projects', $projectId);
                    $byMethod = $project->getAttribute('onboarding', []);
                    if (! \is_array($byMethod)) {
                        $byMethod = [];
                    }

                    $row = $this->stageRow($project, $stageId);
                    if (($row['status'] ?? '') === ONBOARDING_STATUS_COMPLETED) {
                        return $row;
                    }

                    $byMethod[$stageId] = [
                        'status' => ONBOARDING_STATUS_SKIPPED,
                        'at' => DateTime::now(),
                        'actorType' => $this->resolveActorType($apiKey, $user, $mode),
                    ];

                    $project = $dbForPlatform->skipFilters(
                        fn () => $dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                            'onboarding' => $byMethod,
                        ])),
                        APP_PROJECTS_SUBQUERIES
                    );

                    return $this->stageRow($project, $stageId);
                },
                target: 'projects',
            );
        }

        $response->dynamic(new Document($this->formatStageRow($stageId, $row)), Response::MODEL_STAGE);
    }

    /**
     * @return array<string, mixed>|null
     */
    private function stageRow(Document $project, string $stageId): ?array
    {
        $byMethod = $project->getAttribute('onboarding', []);
        if (! \is_array($byMethod)) {
            return null;
        }

        return \is_array($byMethod[$stageId] ?? null) ? $byMethod[$stageId] : null;
    }

    private function assertOnboardingMethod(string $method): void
    {
        if (! \array_key_exists($method, Config::getParam('onboarding', []))) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Unknown SDK method: ' . $method);
        }
    }

    /**
     * @param  array<string, mixed>|null  $row
     * @return array<string, mixed>
     */
    private function formatStageRow(string $method, ?array $row): array
    {
        $status = \is_array($row) ? ($row['status'] ?? null) : null;
        $at = \is_array($row) ? ($row['at'] ?? '') : '';
        $actorType = \is_array($row) ? ($row['actorType'] ?? '') : '';

        return [
            'id' => $method,
            'sdk' => $method,
            'status' => $status ?? 'pending',
            'at' => $at,
            'actorType' => $actorType,
        ];
    }

    private function resolveActorType(?Key $apiKey, User $user, string $mode): string
    {
        if ($apiKey !== null && $apiKey->getRole() === User::ROLE_KEYS) {
            return match ($apiKey->getType()) {
                API_KEY_ACCOUNT => ACTOR_TYPE_KEY_ACCOUNT,
                API_KEY_ORGANIZATION => ACTOR_TYPE_KEY_ORGANIZATION,
                API_KEY_STANDARD, API_KEY_EPHEMERAL => ACTOR_TYPE_KEY_PROJECT,
                default => ACTOR_TYPE_KEY_PROJECT,
            };
        }

        if (! $user->isEmpty()) {
            return $mode === APP_MODE_ADMIN ? ACTOR_TYPE_ADMIN : ACTOR_TYPE_USER;
        }

        return ACTOR_TYPE_GUEST;
    }
}

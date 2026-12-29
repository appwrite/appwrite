<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Policies\Integrity;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Mode;
use Appwrite\Integrity\Token;
use Appwrite\Network\Platform;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Nullable;
use Utopia\Validator\Range;
use Utopia\Validator\WhiteList;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateProjectIntegrityPolicy';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/policies/integrity')
            ->desc('Update integrity policy')
            ->groups(['api', 'project'])
            ->label('scope', ['policies.write', 'project.policies.write'])
            ->label('event', 'projects.[projectId].policies.[policy].update')
            ->label('audits.event', 'projects.[projectId].policies.[policy].update')
            ->label('audits.resource', 'project/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'policies',
                name: 'updateIntegrityPolicy',
                description: <<<EOT
                Update the integrity policy, which decides whether client requests must prove they come from your genuine app. Each platform's integrity provider issues the proof, which the client exchanges for an integrity token. In monitor mode requests without a valid token are counted but let through, so you can see what enforcing would block. In enforced mode they are rejected, so it is only available to projects without web, Windows or Linux platforms, whose apps have no check to pass. If one is added later, its requests are rejected too. Requests with an API key are never checked. The duration sets how long each integrity token lasts before the client creates a new one.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_PROJECT,
                    )
                ],
            ))
            ->param('mode', null, new WhiteList(\array_column(Mode::cases(), 'value'), true), 'Integrity mode. Can be one of: disabled, monitor, enforced.', enum: new Enum(name: 'IntegrityMode'))
            ->param('duration', null, new Nullable(new Range(Token::MIN_DURATION, Token::MAX_DURATION)), 'Integrity token lifetime in seconds, from ' . Token::MIN_DURATION . ' (30 minutes) to ' . Token::MAX_DURATION . ' (7 days). Leave it out to keep the current lifetime, ' . Token::DURATION . ' seconds by default.', true)
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->callback($this->action(...));
    }

    public function action(
        string $mode,
        ?int $duration,
        Response $response,
        Database $dbForPlatform,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
    ): void {
        $project = $dbForPlatform->withTransaction(function () use ($dbForPlatform, $authorization, $project, $mode, $duration): Document {
            $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true));

            // Their apps have no check to pass, and exempting them would let a script claim to be one
            if ($mode === Mode::Enforced->value) {
                foreach ($project->getAttribute('platforms', []) as $platform) {
                    if (\in_array($platform->getAttribute('type'), [Platform::TYPE_WEB, Platform::TYPE_WINDOWS, Platform::TYPE_LINUX], true)) {
                        throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'Enforced mode is only available to projects with just mobile apps. Remove the web, Windows and Linux platforms, or use monitor mode.');
                    }
                }
            }

            $auths = $project->getAttribute('auths', []);
            $auths['integrity'] = $mode;
            if ($duration !== null) {
                $auths['integrityDuration'] = $duration;
            }

            return $authorization->skip(fn () => $dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                'auths' => $auths,
            ])));
        });
        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents
            ->setParam('projectId', $project->getId())
            ->setParam('policy', 'integrity');

        $response->dynamic($project, Response::MODEL_PROJECT);
    }
}

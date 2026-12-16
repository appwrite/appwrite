<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Policies\EmailChangeVerification;

use Appwrite\Event\Event;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;

class Update extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateProjectEmailChangeVerificationPolicy';
    }

    public function __construct()
    {
        $this->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/policies/email-change-verification')
            ->desc('Update email change verification policy')
            ->groups(['api', 'project'])
            ->label('scope', ['policies.write', 'project.policies.write'])
            ->label('event', 'projects.[projectId].policies.[policy].update')
            ->label('audits.event', 'projects.[projectId].policies.[policy].update')
            ->label('audits.resource', 'project/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'policies',
                name: 'updateEmailChangeVerificationPolicy',
                description: <<<EOT
                Configures if a user must confirm a new email address before it replaces the current one. When enabled, updating the account email sends a confirmation link to the new address and requires the `url` param; the current address keeps working until the link is used, and is told about the change once it is.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_PROJECT,
                    )
                ]
            ))
            ->param('enabled', false, new Boolean(false), 'Set whether or not a new email address must be confirmed before it replaces the current one.')
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->callback($this->action(...));
    }

    public function action(
        bool $enabled,
        Response $response,
        Database $dbForPlatform,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents
    ): void {
        $project = $dbForPlatform->withTransaction(function () use ($dbForPlatform, $authorization, $project, $enabled): Document {
            $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true));

            $auths = $project->getAttribute('auths', []);
            $auths['emailChangeVerification'] = $enabled;

            return $authorization->skip(fn () => $dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                'auths' => $auths
            ])));
        });

        $queueForEvents
            ->setParam('projectId', $project->getId())
            ->setParam('policy', 'email-change-verification');

        $response->dynamic($project, Response::MODEL_PROJECT);
    }
}

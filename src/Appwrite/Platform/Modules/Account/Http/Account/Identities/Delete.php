<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Identities;

use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;

class Delete extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'deleteIdentity';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/account/identities/:identityId')
            ->desc('Delete identity')
            ->groups(['api', 'account'])
            ->label('scope', 'account')
            ->label('event', 'users.[userId].identities.[identityId].delete')
            ->label('audits.event', 'identity.delete')
            ->label('audits.resource', 'identity/{request.identityId}')
            ->label('audits.userId', '{user.$id}')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'identities',
                name: 'deleteIdentity',
                description: '/docs/references/account/delete-identity.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_NOCONTENT,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::NONE
            ))
            ->param('identityId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Identity ID.', false, ['dbForProject'])
            ->inject('response')
            ->inject('dbForProject')
            ->inject('queueForEvents')
            ->inject('auditContext')
            ->callback($this->action(...));
    }

    public function action(
        string $identityId,
        Response $response,
        Database $dbForProject,
        Event $queueForEvents,
        AuditContext $auditContext,
    ): void {
        $identity = $dbForProject->getDocument('identities', $identityId);

        if ($identity->isEmpty()) {
            throw new Exception(Exception::USER_IDENTITY_NOT_FOUND);
        }

        $dbForProject->deleteDocument('identities', $identityId);

        // The identity is gone once this returns: keep which provider it was, never its tokens
        $auditContext->setData(AuditContext::identityData($identity, linkedAt: true));

        $queueForEvents
            ->setParam('userId', $identity->getAttribute('userId'))
            ->setParam('identityId', $identity->getId())
            ->setPayload($response->output($identity, Response::MODEL_IDENTITY));

        $response->noContent();
    }
}

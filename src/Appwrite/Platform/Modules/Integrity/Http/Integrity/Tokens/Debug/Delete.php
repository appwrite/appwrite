<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Integrity\Tokens\Debug;

use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Delete extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'deleteDebugToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/integrity/tokens/debug/:debugTokenId')
            ->desc('Delete debug token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'keys.write')
            ->label('audits.event', 'integrity.debugToken.delete')
            ->label('audits.resource', 'integrity.debugToken/{request.debugTokenId}')
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'deleteDebugToken',
                description: <<<EOT
                Delete a debug token. Requests that send it stop passing the integrity check right away.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_NOCONTENT,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::NONE
            ))
            ->param('debugTokenId', '', fn (Database $dbForPlatform) => new UID($dbForPlatform->getMaxUidLength()), 'Debug token ID.', false, ['dbForPlatform'])
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $debugTokenId,
        Response $response,
        Database $dbForPlatform,
        Document $project,
        Authorization $authorization,
    ) {
        $debugToken = $authorization->skip(fn () => $dbForPlatform->getDocument('integrityDebugTokens', $debugTokenId));

        if ($debugToken->isEmpty() || $debugToken->getAttribute('projectInternalId', '') !== $project->getSequence()) {
            throw new Exception(Exception::INTEGRITY_DEBUG_TOKEN_NOT_FOUND);
        }

        if (!$authorization->skip(fn () => $dbForPlatform->deleteDocument('integrityDebugTokens', $debugToken->getId()))) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to remove document from DB');
        }

        $response->noContent();
    }
}

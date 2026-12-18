<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Integrity\DebugTokens;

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
        return 'deleteIntegrityDebugToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/project/integrity/debug-tokens/:debugTokenId')
            ->desc('Delete integrity debug token')
            ->groups(['api', 'project'])
            ->label('scope', 'keys.write')
            ->label('audits.event', 'project.integrityDebugToken.delete')
            ->label('audits.resource', 'project.integrityDebugToken/{request.debugTokenId}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'integrity',
                name: 'deleteIntegrityDebugToken',
                description: <<<EOT
                Delete a debug token. Apps using it can no longer get new integrity tokens with it; integrity tokens it already gave out last until they expire.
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

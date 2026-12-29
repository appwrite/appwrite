<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Integrity\Jwks;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Integrity\Base;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

/**
 * The public key a customer's own backend verifies integrity tokens with. Not in the SDKs:
 * JWT libraries fetch it by URL, with no Appwrite headers.
 */
class Get extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'getIntegrityJwks';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/integrity/:projectId/.well-known/jwks.json')
            ->desc('Get integrity public keys')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            ->label('origin', '*')
            ->label('docs', false)
            ->param('projectId', '', fn (Database $dbForPlatform) => new UID($dbForPlatform->getMaxUidLength()), 'Project ID.', false, ['dbForPlatform'])
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $projectId,
        Response $response,
        Database $dbForPlatform,
        Authorization $authorization,
    ): void {
        $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $projectId));
        if ($project->isEmpty()) {
            throw new Exception(Exception::PROJECT_NOT_FOUND);
        }

        // No key until the project's first token, so there is nothing to verify yet
        $keys = empty($project->getAttribute('privateKey')) || empty($project->getAttribute('publicKey'))
            ? []
            : [$this->getIssuer($project, $dbForPlatform, $authorization)->getPublicJwk()];

        $response->json(['keys' => $keys]);
    }
}

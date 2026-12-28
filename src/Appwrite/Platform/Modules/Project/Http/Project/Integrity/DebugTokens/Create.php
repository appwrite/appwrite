<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Integrity\DebugTokens;

use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;

class Create extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'createIntegrityDebugToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/integrity/debug-tokens')
            ->desc('Create integrity debug token')
            ->groups(['api', 'project'])
            // Passes the integrity check like a key passes auth, so it takes the keys scope
            ->label('scope', 'keys.write')
            ->label('audits.event', 'project.integrityDebugToken.create')
            ->label('audits.resource', 'project.integrityDebugToken/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'integrity',
                name: 'createIntegrityDebugToken',
                description: <<<EOT
                Create a debug token, so an app on a simulator, an emulator or a CI runner, which cannot pass Play Integrity or App Attest, can still get integrity tokens. The app exchanges the secret with [Create debug token](/docs/references/cloud/client-android/integrity#createDebugToken). The secret is returned only once, here. Requests from debug tokens are counted apart from verified ones. Never ship a debug token in a released app; delete it when it is no longer needed.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_DEBUG_TOKEN,
                    )
                ],
            ))
            ->param('debugTokenId', '', fn (Database $dbForPlatform) => new CustomId(false, $dbForPlatform->getMaxUidLength()), 'Debug token ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.', false, ['dbForPlatform'])
            ->param('name', '', new Text(128, requireNonBlank: true), 'Debug token name, such as the device or CI job that uses it. Max length: 128 chars.')
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $debugTokenId,
        string $name,
        Response $response,
        Database $dbForPlatform,
        Document $project,
        Authorization $authorization,
    ) {
        $secret = \bin2hex(\random_bytes(32));

        try {
            $debugToken = $authorization->skip(fn () => $dbForPlatform->createDocument('integrityDebugTokens', new Document([
                '$id' => $debugTokenId === 'unique()' ? Id::unique() : $debugTokenId,
                '$permissions' => [],
                'projectInternalId' => $project->getSequence(),
                'projectId' => $project->getId(),
                'name' => $name,
                'hash' => \hash('sha256', $secret),
            ])));
        } catch (DuplicateException) {
            throw new Exception(Exception::INTEGRITY_DEBUG_TOKEN_ALREADY_EXISTS);
        }

        $debugToken->setAttribute('secret', $secret);

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($debugToken, Response::MODEL_INTEGRITY_DEBUG_TOKEN);
    }
}

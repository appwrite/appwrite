<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Integrity\Tokens\Debug;

use Appwrite\Extend\Exception;
use Appwrite\Integrity\Provider;
use Appwrite\Platform\Modules\Integrity\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;

class Create extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'createDebugToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/integrity/tokens/debug')
            ->desc('Create debug token')
            ->groups(['api', 'integrity'])
            // Passes the integrity check like a key passes auth, so it takes the keys scope
            ->label('scope', 'keys.write')
            ->label('audits.event', 'integrity.debugToken.create')
            ->label('audits.resource', 'integrity.debugToken/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'createDebugToken',
                description: <<<EOT
                Create a debug token for a simulator, an emulator or a CI runner, which cannot pass its platform's integrity check. The app sends the returned token in the X-Appwrite-Integrity header as is, from any platform, until it expires or you delete it. The token is returned only once, here. Requests that send it are counted as debug, never as verified. Never ship a debug token in a released app.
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
            ->param('expire', '', new DatetimeValidator(requireDateInFuture: true), 'Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format.')
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $debugTokenId,
        string $name,
        string $expire,
        Response $response,
        Database $dbForPlatform,
        Document $project,
        Authorization $authorization,
    ): void {
        $debugTokenId = $debugTokenId === 'unique()' ? Id::unique() : $debugTokenId;
        $token = $this->getIssuer($project, $dbForPlatform, $authorization)
            ->issue($project->getId(), $debugTokenId, Provider::Debug, new \DateTime($expire)->getTimestamp());

        $debugToken = new Document([
            '$id' => $debugTokenId,
            '$permissions' => [],
            'projectInternalId' => $project->getSequence(),
            'projectId' => $project->getId(),
            'name' => $name,
            'hash' => \hash('sha256', $token),
            'expire' => $expire,
        ]);

        try {
            // Locked against a transfer claim, which deletes the project's debug tokens as it moves the
            // project: one created while the claim runs would otherwise survive it with the previous owner
            $debugToken = $authorization->skip(fn () => $dbForPlatform->withTransaction(function () use ($dbForPlatform, $project, $debugToken) {
                $locked = $dbForPlatform->getDocument('projects', $project->getId(), [Query::select(['teamInternalId'])], forUpdate: true);
                if ($locked->isEmpty() || $locked->getAttribute('teamInternalId') !== $project->getAttribute('teamInternalId')) {
                    throw new Exception(Exception::PROJECT_NOT_FOUND);
                }

                return $dbForPlatform->createDocument('integrityDebugTokens', $debugToken);
            }));
        } catch (DuplicateException) {
            throw new Exception(Exception::INTEGRITY_DEBUG_TOKEN_ALREADY_EXISTS);
        }

        $debugToken->setAttribute('token', $token);

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($debugToken, Response::MODEL_INTEGRITY_DEBUG_TOKEN);
    }
}

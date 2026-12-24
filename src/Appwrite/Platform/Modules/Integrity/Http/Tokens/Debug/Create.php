<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\Debug;

use Appwrite\Abuse\Limit;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Provider;
use Appwrite\Integrity\Token;
use Appwrite\Platform\Modules\Integrity\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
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
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'createDebugToken',
                description: <<<EOT
                Exchange a debug token secret for an integrity token, on a simulator, an emulator or a CI runner that cannot pass its platform's check. Create the secret in the Console or with the project API. Works from any platform. Requests made with it are counted as debug, never as verified. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('secret', '', new Text(256, requireNonBlank: true), 'Debug token secret.')
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $secret,
        Request $request,
        Response $response,
        Document $project,
        Database $dbForPlatform,
        Authorization $authorization,
    ): void {
        $debugToken = $authorization->skip(fn () => $dbForPlatform->findOne('integrityDebugTokens', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('hash', [\hash('sha256', $secret)]),
        ]));

        if ($debugToken->isEmpty()) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED, 'The debug token was not found. It may have been deleted.');
        }

        // Any platform, set up or not: debug tokens exist for apps that cannot pass a check yet
        $platformId = $this->getPlatform($project, $request)?->getId() ?? '';
        $ttl = $project->getAttribute('auths', [])['integrityDuration'] ?? Token::DURATION;

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                'token' => Token::sign($project->getId(), $platformId, Provider::Debug, $ttl),
                'expire' => DateTime::addSeconds(new \DateTime(), $ttl),
                'ttl' => $ttl,
            ]), Response::MODEL_INTEGRITY_TOKEN);
    }
}

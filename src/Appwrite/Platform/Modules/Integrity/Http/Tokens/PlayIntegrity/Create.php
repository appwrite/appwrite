<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\PlayIntegrity;

use Appwrite\Abuse\Limit;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Challenge;
use Appwrite\Integrity\Provider;
use Appwrite\Platform\Modules\Integrity\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Cache\Cache;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Create extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'createPlayIntegrityToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/integrity/tokens/play-integrity')
            ->desc('Create Play Integrity token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'createPlayIntegrityToken',
                description: <<<EOT
                Start a Play Integrity check, when the request's Android platform uses Play Integrity. Prepare a standard Play Integrity request with the returned `cloudProjectNumber`, request a token with the hex SHA-256 of `challenge` as its `requestHash`, then call [Update Play Integrity token](/docs/references/cloud/client-android/integrity#updatePlayIntegrityToken) with the challenge ID and the Play Integrity token to receive an integrity token. The challenge expires after 5 minutes and can be answered once.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_CHALLENGE,
                    )
                ],
            ))
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('cache')
            ->callback($this->action(...));
    }

    public function action(
        Request $request,
        Response $response,
        Document $project,
        Cache $cache,
    ): void {
        $platform = $this->getPlatform($project, $request);
        if ($platform === null || $this->getProvider($platform) !== Provider::PlayIntegrity) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'The request\'s platform does not use Play Integrity.');
        }

        $challenge = \bin2hex(\random_bytes(32));

        $challengeId = Id::unique();
        $cache->save(Challenge::key($project->getId(), $challengeId), $challenge, ttl: Challenge::ATTESTATION_TTL);

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                '$id' => $challengeId,
                'challenge' => $challenge,
                'cloudProjectNumber' => ($platform->getAttribute('integrity') ?? [])['cloudProjectNumber'] ?? '',
                'expire' => DateTime::addSeconds(new \DateTime(), Challenge::ATTESTATION_TTL),
            ]), Response::MODEL_INTEGRITY_CHALLENGE);
    }
}

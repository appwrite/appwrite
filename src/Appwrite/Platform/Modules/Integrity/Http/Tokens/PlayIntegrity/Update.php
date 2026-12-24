<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\PlayIntegrity;

use Appwrite\Abuse\Limit;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Challenge;
use Appwrite\Integrity\Provider;
use Appwrite\Integrity\Token;
use Appwrite\Platform\Modules\Integrity\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Psr\Http\Client\ClientExceptionInterface;
use Utopia\Abuse\Challenge\Nonce;
use Utopia\Abuse\PlayIntegrity;
use Utopia\Cache\Cache;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;

class Update extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'updatePlayIntegrityToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/integrity/tokens/play-integrity')
            ->desc('Update Play Integrity token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'updatePlayIntegrityToken',
                description: <<<EOT
                Complete a Play Integrity check started with [Create Play Integrity token](/docs/references/cloud/client-android/integrity#createPlayIntegrityToken). Pass the challenge ID and the token from the Play Integrity API. Appwrite has Google decode it and requires the challenge's request hash, an app recognized by Google Play, the platform's package name, the device level the platform asks for, a token under 5 minutes old and, when the platform lists fingerprints, a matching signing certificate. Send the integrity token in the X-Appwrite-Integrity header until it expires, then start a new check. Each challenge can only be answered once.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('challengeId', '', new UID(), 'Challenge ID returned by createPlayIntegrityToken.')
            ->param('token', '', new Text(16384, requireNonBlank: true), 'Token returned by the Play Integrity API for the challenge.')
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('nonces')
            ->inject('cache')
            ->callback($this->action(...));
    }

    public function action(
        string $challengeId,
        string $token,
        Request $request,
        Response $response,
        Document $project,
        Nonce $nonces,
        Cache $cache,
    ): void {
        $platform = $this->getPlatform($project, $request);
        if ($platform === null || $this->getProvider($platform) !== Provider::PlayIntegrity) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'The request\'s platform does not use Play Integrity.');
        }

        $challenge = $cache->load(Challenge::key($project->getId(), $challengeId), Challenge::ATTESTATION_TTL);
        if (!\is_string($challenge)) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED, 'The challenge was not found or has expired. Create a new one.');
        }

        // Spent before Google is asked, so one challenge never buys two tokens
        try {
            $fresh = $nonces->withParam('{purpose}', 'integrity-play-integrity')->consume($challengeId, Challenge::ATTESTATION_TTL);
        } catch (\Throwable) {
            throw new Exception(Exception::INTEGRITY_PROVIDER_UNAVAILABLE);
        }

        if (!$fresh) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED, 'The challenge was already answered. Create a new one.');
        }

        $integrity = $platform->getAttribute('integrity') ?? [];

        try {
            $verified = new PlayIntegrity($integrity['secret'] ?? '')->verify(
                $token,
                $platform->getAttribute('key', ''),
                \hash('sha256', $challenge),
                $platform->getAttribute('fingerprints', []),
                $integrity['deviceIntegrity'] ?? PlayIntegrity::DEVICE_NONE,
                $integrity['allowUnrecognizedVersion'] ?? false,
            );
        } catch (ClientExceptionInterface) {
            throw new Exception(Exception::INTEGRITY_PROVIDER_UNAVAILABLE, 'Play Integrity could not be reached. Create a new challenge and try again.');
        }

        if (!$verified) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED);
        }

        $ttl = $project->getAttribute('auths', [])['integrityDuration'] ?? Token::DURATION;

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                'token' => Token::sign($project->getId(), $platform->getId(), Provider::PlayIntegrity, $ttl),
                'expire' => DateTime::addSeconds(new \DateTime(), $ttl),
                'ttl' => $ttl,
            ]), Response::MODEL_INTEGRITY_TOKEN);
    }
}

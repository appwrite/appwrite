<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\ProofOfWork;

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
use Utopia\Abuse\Challenge\Nonce;
use Utopia\Abuse\Challenge\ProofOfWork;
use Utopia\Abuse\Challenge\Status;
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
        return 'updateProofOfWorkToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/integrity/tokens/proof-of-work')
            ->desc('Update proof-of-work token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'updateProofOfWorkToken',
                description: <<<EOT
                Complete a proof-of-work check started with [Create proof-of-work token](/docs/references/cloud/client-web/integrity#createProofOfWorkToken). Pass the challenge ID and the answer to receive an integrity token. Send it in the X-Appwrite-Integrity header until it expires, then start a new check. Each challenge can only be answered once.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('challengeId', '', new UID(), 'Challenge ID returned by createProofOfWorkToken.')
            ->param('answer', '', new Text(256, requireNonBlank: true), 'Answer to the challenge: a string where the SHA-256 of the nonce, a colon and the answer starts with at least `difficulty` zero bits.')
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('nonces')
            ->inject('cache')
            ->callback($this->action(...));
    }

    public function action(
        string $challengeId,
        string $answer,
        Request $request,
        Response $response,
        Document $project,
        Nonce $nonces,
        Cache $cache,
    ): void {
        $platform = $this->getPlatform($project, $request);
        if ($platform === null || $this->getProvider($platform) !== Provider::ProofOfWork) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'The request\'s platform does not use proof-of-work.');
        }

        $challenge = $cache->load(Challenge::key($project->getId(), $challengeId), ProofOfWork::DEFAULT_TTL);
        if (!\is_string($challenge)) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED, 'The challenge was not found or has expired. Create a new one.');
        }

        // Single use comes from the nonce store, which an attempt from another client never spends
        $result = Challenge::create($nonces, $project->getId(), $platform->getId(), $request->getIP(), $request->getUserAgent())->verify($challenge, $answer);
        if ($result->status === Status::Unavailable) {
            throw new Exception(Exception::INTEGRITY_PROVIDER_UNAVAILABLE);
        }

        if (!$result->isValid()) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED);
        }

        $ttl = $project->getAttribute('auths', [])['integrityDuration'] ?? Token::DURATION;

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                'token' => Token::sign($project->getId(), $platform->getId(), Provider::ProofOfWork, $ttl),
                'expire' => DateTime::addSeconds(new \DateTime(), $ttl),
                'ttl' => $ttl,
            ]), Response::MODEL_INTEGRITY_TOKEN);
    }
}

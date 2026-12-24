<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\ProofOfWork;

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
use Utopia\Abuse\Challenge\Nonce;
use Utopia\Abuse\Challenge\ProofOfWork;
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
        return 'createProofOfWorkToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/integrity/tokens/proof-of-work')
            ->desc('Create proof-of-work token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'createProofOfWorkToken',
                description: <<<EOT
                Start a proof-of-work check, when the request's web platform uses proof-of-work. Find an answer where the SHA-256 of the returned nonce, a colon and the answer starts with at least `difficulty` zero bits. Then call [Update proof-of-work token](/docs/references/cloud/client-web/integrity#updateProofOfWorkToken) with the challenge ID and the answer to receive an integrity token. The challenge expires after 2 minutes and can be answered once, from the client it was created for.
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
            ->inject('nonces')
            ->inject('cache')
            ->callback($this->action(...));
    }

    public function action(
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

        $challenge = Challenge::create($nonces, $project->getId(), $platform->getId(), $request->getIP(), $request->getUserAgent())->issue();

        $challengeId = Id::unique();
        $cache->save(Challenge::key($project->getId(), $challengeId), $challenge->value, ttl: ProofOfWork::DEFAULT_TTL);

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                '$id' => $challengeId,
                'nonce' => $challenge->nonce,
                'difficulty' => $challenge->difficulty,
                'expire' => DateTime::addSeconds(new \DateTime(), ProofOfWork::DEFAULT_TTL),
            ]), Response::MODEL_INTEGRITY_CHALLENGE);
    }
}

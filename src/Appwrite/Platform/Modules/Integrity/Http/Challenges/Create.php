<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Challenges;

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
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createIntegrityChallenge';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/integrity/challenges')
            ->desc('Create integrity challenge')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'challenges',
                name: 'createChallenge',
                description: <<<EOT
                Create a proof-of-work challenge for a web app whose platform uses Appwrite's own check. Find an answer where the SHA-256 of the nonce, a colon and the answer starts with at least `difficulty` zero bits, then send the challenge token and the answer to create an integrity token. Each challenge can be answered once, from the client it was created for, before it expires.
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
            ->callback($this->action(...));
    }

    public function action(
        Request $request,
        Response $response,
        Document $project,
        Nonce $nonces,
    ): void {
        $platform = $this->getPlatform($project, $request);
        if ($platform === null || $this->getProvider($platform) !== Provider::ProofOfWork) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED);
        }

        $challenge = Challenge::create($nonces, $project->getId(), $platform->getId(), $request->getIP(), $request->getUserAgent())->issue();

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                'token' => $challenge->value,
                'nonce' => $challenge->nonce,
                'difficulty' => $challenge->difficulty,
                'expire' => DateTime::addSeconds(new \DateTime(), ProofOfWork::DEFAULT_TTL),
            ]), Response::MODEL_INTEGRITY_CHALLENGE);
    }
}

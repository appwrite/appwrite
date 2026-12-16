<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens;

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
use Utopia\Abuse\ReCaptcha;
use Utopia\Abuse\Turnstile;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createIntegrityToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/integrity/tokens')
            ->desc('Create integrity token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'createToken',
                description: <<<EOT
                Exchange a token from the platform's integrity provider, such as a Play Integrity token on Android or a Turnstile or reCAPTCHA token on the web, for an integrity token. For Appwrite's proof-of-work check, send the challenge token and its answer. The platform is the one the request's origin belongs to. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('token', '', new Text(16384, requireNonBlank: true), 'Token from the platform\'s integrity provider, or the challenge token for proof-of-work.')
            ->param('answer', '', new Text(256), 'Answer to the proof-of-work challenge. Required when the platform uses proof-of-work.', optional: true)
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('nonces')
            ->callback($this->action(...));
    }

    public function action(
        string $token,
        string $answer,
        Request $request,
        Response $response,
        Document $project,
        Nonce $nonces,
    ): void {
        $platform = $this->getPlatform($project, $request);
        if ($platform === null) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED);
        }

        $host = \strtolower((string) \parse_url($request->getOrigin(), PHP_URL_HOST));
        $secret = ($platform->getAttribute('integrity') ?? [])['secret'] ?? '';

        try {
            $verified = match ($this->getProvider($platform)) {
                Provider::ProofOfWork => Challenge::create($nonces, $project->getId(), $platform->getId(), $request->getIP(), $request->getUserAgent())->verify($token, $answer)->isValid(),
                Provider::Turnstile => new Turnstile($secret)->verify($token, $request->getIP(), $host),
                Provider::ReCaptcha => new ReCaptcha($secret)->verify($token, $request->getIP(), hostname: $host),
                Provider::PlayIntegrity => new PlayIntegrity($secret)->verify($token, $platform->getAttribute('key', ''), $platform->getAttribute('fingerprints', [])),
                null => throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED),
            };
        } catch (ClientExceptionInterface) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED, 'The integrity provider could not be reached. Try again.');
        }

        if (!$verified) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED);
        }

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                'token' => Token::sign($project->getId(), $platform->getId()),
                'expire' => DateTime::addSeconds(new \DateTime(), Token::DURATION),
            ]), Response::MODEL_INTEGRITY_TOKEN);
    }
}

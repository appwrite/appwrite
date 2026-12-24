<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\Turnstile;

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
use Psr\Http\Client\ClientExceptionInterface;
use Utopia\Abuse\Turnstile;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;

class Create extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'createTurnstileToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/integrity/tokens/turnstile')
            ->desc('Create Turnstile token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'createTurnstileToken',
                description: <<<EOT
                Exchange a Cloudflare Turnstile token for an integrity token, when the request's web platform uses Turnstile. Pass the token the Turnstile widget returns. Appwrite checks it with Cloudflare, including that it was solved on the platform's hostname. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('token', '', new Text(2048, requireNonBlank: true), 'Token returned by the Turnstile widget.')
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $token,
        Request $request,
        Response $response,
        Document $project,
    ): void {
        $platform = $this->getPlatform($project, $request);
        if ($platform === null || $this->getProvider($platform) !== Provider::Turnstile) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'The request\'s platform does not use Turnstile.');
        }

        $host = \strtolower((string) \parse_url($request->getOrigin(), PHP_URL_HOST));
        $secret = ($platform->getAttribute('integrity') ?? [])['secret'] ?? '';

        try {
            $verified = new Turnstile($secret)->verify($token, $request->getIP(), $host);
        } catch (ClientExceptionInterface) {
            throw new Exception(Exception::INTEGRITY_PROVIDER_UNAVAILABLE, 'Turnstile could not be reached. Try again.');
        }

        if (!$verified) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED);
        }

        $ttl = $project->getAttribute('auths', [])['integrityDuration'] ?? Token::DURATION;

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                'token' => Token::sign($project->getId(), $platform->getId(), Provider::Turnstile, $ttl),
                'expire' => DateTime::addSeconds(new \DateTime(), $ttl),
                'ttl' => $ttl,
            ]), Response::MODEL_INTEGRITY_TOKEN);
    }
}

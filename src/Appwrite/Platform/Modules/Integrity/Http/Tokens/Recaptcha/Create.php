<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\Recaptcha;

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
use Utopia\Abuse\ReCaptcha;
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
        return 'createRecaptchaToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/integrity/tokens/recaptcha')
            ->desc('Create reCAPTCHA token')
            ->groups(['api', 'integrity'])
            ->label('scope', 'public')
            // Clients call this to get the token, so it cannot require one
            ->label('integrity', false)
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'integrity',
                group: 'tokens',
                name: 'createRecaptchaToken',
                description: <<<EOT
                Exchange a Google reCAPTCHA v3 token for an integrity token, when the request's web platform uses reCAPTCHA. Pass the token from `grecaptcha.execute()` and the action you passed to it. Appwrite checks it with Google, including its score, that it was solved on the platform's hostname for that action, and that Google reports no error. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('token', '', new Text(4096, requireNonBlank: true), 'Token returned by reCAPTCHA.')
            ->param('action', 'integrity', new Text(128, requireNonBlank: true), 'Action passed to `grecaptcha.execute()` for this token. Defaults to "integrity".', true)
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $token,
        string $action,
        Request $request,
        Response $response,
        Document $project,
    ): void {
        $platform = $this->getPlatform($project, $request);
        if ($platform === null || $this->getProvider($platform) !== Provider::ReCaptcha) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'The request\'s platform does not use reCAPTCHA.');
        }

        $host = \strtolower((string) \parse_url($request->getOrigin(), PHP_URL_HOST));
        $secret = ($platform->getAttribute('integrity') ?? [])['secret'] ?? '';

        try {
            $verified = new ReCaptcha($secret)->verify($token, $request->getIP(), hostname: $host, action: $action);
        } catch (ClientExceptionInterface) {
            throw new Exception(Exception::INTEGRITY_PROVIDER_UNAVAILABLE, 'reCAPTCHA could not be reached. Try again.');
        }

        if (!$verified) {
            throw new Exception(Exception::INTEGRITY_VERIFICATION_FAILED);
        }

        $ttl = $project->getAttribute('auths', [])['integrityDuration'] ?? Token::DURATION;

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic(new Document([
                'token' => Token::sign($project->getId(), $platform->getId(), Provider::ReCaptcha, $ttl),
                'expire' => DateTime::addSeconds(new \DateTime(), $ttl),
                'ttl' => $ttl,
            ]), Response::MODEL_INTEGRITY_TOKEN);
    }
}

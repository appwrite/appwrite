<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens;

use Appwrite\Abuse\Limit;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Provider;
use Appwrite\Integrity\Token;
use Appwrite\Network\Platform;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Psr\Http\Client\ClientExceptionInterface;
use Utopia\Abuse\PlayIntegrity;
use Utopia\Abuse\ReCaptcha;
use Utopia\Abuse\Turnstile;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Hostname;
use Utopia\Validator\Text;

class Create extends Action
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
                Exchange a token from the platform's integrity provider, such as a Play Integrity token on Android or a Turnstile or reCAPTCHA token on the web, for an integrity token. The platform is the one the request's origin belongs to. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('token', '', new Text(16384, requireNonBlank: true), 'Token from the platform\'s integrity provider.')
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
        $origin = $request->getOrigin();
        $scheme = \strtolower((string) \parse_url($origin, PHP_URL_SCHEME));
        $host = \strtolower((string) \parse_url($origin, PHP_URL_HOST));

        $platform = $this->getPlatform($project, $scheme, $host);
        if ($platform === null) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED);
        }

        $integrity = $platform->getAttribute('integrity');
        $secret = $integrity['secret'] ?? '';

        try {
            $verified = match (Provider::tryFrom($integrity['provider'] ?? '')) {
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

    /**
     * The platform the request's origin belongs to, among those with an integrity provider.
     */
    private function getPlatform(Document $project, string $scheme, string $host): ?Document
    {
        foreach ($project->getAttribute('platforms', []) as $platform) {
            if (empty($platform->getAttribute('integrity'))) {
                continue;
            }

            $matches = match ($platform->getAttribute('type')) {
                Platform::TYPE_WEB => \in_array($scheme, [Platform::SCHEME_HTTP, Platform::SCHEME_HTTPS], true)
                    && new Hostname([$platform->getAttribute('hostname', '')])->isValid($host),
                Platform::TYPE_ANDROID => $scheme === Platform::SCHEME_ANDROID
                    && $host === \strtolower($platform->getAttribute('key', '')),
                default => false,
            };

            if ($matches) {
                return $platform;
            }
        }

        return null;
    }
}

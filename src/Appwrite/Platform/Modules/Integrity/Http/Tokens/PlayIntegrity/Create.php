<?php

namespace Appwrite\Platform\Modules\Integrity\Http\Tokens\PlayIntegrity;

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
use Utopia\Abuse\PlayIntegrity;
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
                Exchange a Play Integrity token for an integrity token, when the request's Android platform uses Play Integrity. Pass the token from the Play Integrity API. Appwrite has Google decode it and requires an app recognized by Play, a device that meets device integrity, the platform's package name, a token under 5 minutes old and, when the platform lists fingerprints, a matching signing certificate. Send the integrity token in the X-Appwrite-Integrity header until it expires, then create a new one.
                EOT,
                auth: [AuthType::SESSION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_INTEGRITY_TOKEN,
                    )
                ],
            ))
            ->param('token', '', new Text(16384, requireNonBlank: true), 'Token returned by the Play Integrity API.')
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
        if ($platform === null || $this->getProvider($platform) !== Provider::PlayIntegrity) {
            throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'The request\'s platform does not use Play Integrity.');
        }

        $secret = ($platform->getAttribute('integrity') ?? [])['secret'] ?? '';

        try {
            $verified = new PlayIntegrity($secret)->verify($token, $platform->getAttribute('key', ''), $platform->getAttribute('fingerprints', []));
        } catch (ClientExceptionInterface) {
            throw new Exception(Exception::INTEGRITY_PROVIDER_UNAVAILABLE, 'Play Integrity could not be reached. Try again.');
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

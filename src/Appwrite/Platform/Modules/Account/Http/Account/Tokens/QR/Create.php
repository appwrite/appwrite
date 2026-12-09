<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR;

use Appwrite\Abuse\Limit;
use Appwrite\Detector\Detector;
use Appwrite\Extend\Exception;
use Appwrite\Geo\Geo;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Template\Template;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Auth\Hashes\Sha;
use Utopia\Auth\Proofs\Phrase;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Validator\Authorization;
use Utopia\Locale\Locale;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;

class Create extends Action
{
    use HTTP;

    /**
     * What the QR code avatar accepts as text, so the returned URL always fits the endpoint that draws it.
     */
    private const int URL_LENGTH = 512;

    public static function getName(): string
    {
        return 'createQRToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/tokens/qr')
            ->desc('Create QR token')
            ->groups(['api', 'account', 'auth'])
            ->label('scope', 'sessions.write')
            ->label('auth.type', 'qr')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'tokens',
                name: 'createQRToken',
                description: <<<EOT
                Start signing in on this device by approving the sign-in from another device where the user is already signed in. Show the returned `url` as a QR code, for example with the [QR code avatar](/docs/references/cloud/client-web/avatars#getQR), and keep the returned `secret` on this device. The signed-in device scans the code, reads the request with [Get QR token](/docs/references/cloud/client-web/account#getQRToken) and approves or rejects it with [Update QR token status](/docs/references/cloud/client-web/account#updateQRTokenStatus). Meanwhile, poll [Get QR token status](/docs/references/cloud/client-web/account#getQRTokenStatus) with the token ID and secret, or subscribe to the `qrTokens.{tokenId}` [Realtime](/docs/apis/realtime) channel. Once the status is `approved`, exchange the token ID and secret for a session with [Create session](/docs/references/cloud/client-web/account#createSession). The token expires after 5 minutes.
                EOT,
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_QR_TOKEN,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->label('abuse', [Limit::attempts(['url', 'ip'], 60)])
            ->param('url', '', fn ($redirectValidator) => $redirectValidator, 'URL the QR code opens on the signed-in device. The token ID is added to it as the `tokenId` query parameter. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API.', false, ['redirectValidator'])
            ->param('phrase', false, new Boolean(), 'Toggle for security phrase. If enabled, a randomly generated phrase is included in the response and shown to the user who approves the sign-in. Confirming phrases match increases the security of your authentication flow.', true)
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('locale')
            ->inject('geo')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $url,
        bool $phrase,
        Request $request,
        Response $response,
        Database $dbForProject,
        Locale $locale,
        Geo $geo,
        Authorization $authorization,
    ): void {
        $tokenId = Id::unique();

        $link = Template::parseURL($url);
        if ($link === false) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `url` param: URL must have a host or a path after its scheme.');
        }
        $link['query'] = Template::mergeQuery($link['query'] ?? '', ['tokenId' => $tokenId]);
        $link = Template::unParseURL($link);
        if (\strlen($link) > self::URL_LENGTH) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `url` param: URL with the token ID added must be at most ' . self::URL_LENGTH . ' chars long.');
        }

        $proofForToken = new ProofsToken(TOKEN_LENGTH_QR);
        $proofForToken->setHash(new Sha());
        $secret = $proofForToken->generate();

        $detector = new Detector($request->getUserAgent('UNKNOWN'));
        $record = $geo->get($request->getClientIP());

        // The device asking to be signed in is stored with the token, for the user to recognise before deciding.
        // Nobody owns the token until it is approved, so it carries no permissions and is only read past them.
        $token = $authorization->skip(fn () => $dbForProject->createDocument('qrTokens', new Document(\array_merge(
            [
                '$id' => $tokenId,
                'secret' => $proofForToken->hash($secret), // One way hash encryption to protect DB leak
                'phrase' => $phrase ? (new Phrase())->generate() : '',
                'status' => QR_TOKEN_STATUS_PENDING,
                'url' => $link,
                'userId' => '',
                'userInternalId' => '',
                'userAgent' => $request->getUserAgent('UNKNOWN'),
                'ip' => $request->getClientIP(),
                'countryCode' => \strtolower($record->getCountryCode()),
                'expire' => DateTime::addSeconds(new \DateTime(), TOKEN_EXPIRATION_QR),
            ],
            $detector->getOS(),
            $detector->getClient(),
            $detector->getDevice()
        ))));

        $token
            ->setAttribute('secret', $secret)
            ->setAttribute('countryName', $locale->getText('countries.' . $token->getAttribute('countryCode'), $locale->getText('locale.country.unknown')));

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($token, Response::MODEL_QR_TOKEN);
    }
}

<?php

namespace Appwrite\Platform\Modules\Mock\Http\Mock\Tests\Videos\PlayReady\Licenses;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;

/**
 * A PlayReady licence server, for the e2e suite: it answers a SOAP licence
 * request with a licence naming its configuration, as Microsoft's test server
 * takes the key in its query string, and faults on anything a device would not
 * have sent. Development mode only.
 */
class Create extends Action
{
    use HTTP;

    private const ACQUIRE = '"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense"';

    public static function getName(): string
    {
        return 'createMockPlayReadyLicense';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/mock/tests/videos/playready/rightsmanager.asmx')
            ->desc('PlayReady licence server')
            ->groups(['mock'])
            ->label('scope', 'public')
            ->label('docs', false)
            ->label('mock', true)
            ->inject('request')
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(Request $request, Response $response): void
    {
        // A POST route takes its params from the body, and this one is SOAP,
        // so the configuration is read from the query string itself.
        $cfg = (string) $request->getQuery('cfg', '');

        if (System::getEnv('_APP_ENV', 'production') !== 'development') {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED);
        }

        $challenge = $request->getRawPayload();
        $valid = $request->getHeaderLine('soapaction') === self::ACQUIRE
            && \str_starts_with($request->getHeaderLine('content-type'), 'text/xml')
            && \str_contains($challenge, '<challenge');

        $response->setContentType('text/xml; charset=utf-8');

        if (!$valid) {
            $response
                ->setStatusCode(500)
                ->send('<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/"><soap:Body><soap:Fault><faultcode>soap:Client</faultcode><faultstring>Invalid licence request</faultstring></soap:Fault></soap:Body></soap:Envelope>');

            return;
        }

        $response->send(
            '<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/"><soap:Body><AcquireLicenseResponse><License>'
            . \htmlspecialchars('playready ' . $cfg . ' ' . \strlen($challenge), ENT_XML1)
            . '</License></AcquireLicenseResponse></soap:Body></soap:Envelope>'
        );
    }
}

<?php

namespace Appwrite\Platform\Modules\Health\Http\Health\Geo;

use Appwrite\Extend\Exception;
use Appwrite\Utopia\Response;
use Utopia\Database\Document;
use Utopia\Geo\Database;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Get extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'getGeo';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/health/geo')
            ->desc('Get geo')
            ->groups(['api', 'health'])
            ->label('scope', 'health.read')
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(Response $response): void
    {
        $checkStart = \microtime(true);

        // The database is embedded in the utopia extension: there is no service to reach, so
        // the check is that it answers an address every edition holds.
        if (Database::lookup('8.8.8.8') === null) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Geo database has no answer');
        }

        $response->dynamic(new Document([
            'name' => 'geo',
            'status' => 'pass',
            'ping' => \round((\microtime(true) - $checkStart) * 1000),
        ]), Response::MODEL_HEALTH_STATUS);
    }
}

<?php

namespace Appwrite\Platform\Modules\Databases\Http\Init;

use Appwrite\Extend\Exception;
use Appwrite\Utopia\Request;
use Utopia\Http\Route;
use Utopia\Platform\Action;

/**
 * Refuses a `transactionId` sent in the query string of a write.
 *
 * Writes read their params from the request body only, so a query string `transactionId` never reached the
 * action: the write was applied immediately instead of being staged, and a later rollback reverted nothing.
 * Failing loudly keeps a caller from believing an operation was staged when it was not.
 */
class TransactionParam extends Action
{
    private const string PARAM = 'transactionId';

    private const array WRITE_METHODS = [
        Request::METHOD_POST,
        Request::METHOD_PUT,
        Request::METHOD_PATCH,
        Request::METHOD_DELETE,
    ];

    public static function getName(): string
    {
        return 'databasesTransactionParam';
    }

    public function __construct()
    {
        $this
            ->setType(Action::TYPE_INIT)
            ->groups(['api', 'database'])
            ->inject('request')
            ->inject('route')
            ->callback($this->action(...));
    }

    public function action(Request $request, ?Route $route): void
    {
        if ($route === null || !\in_array($request->getMethod(), self::WRITE_METHODS, true)) {
            return;
        }

        // Only routes that take the transaction as a body param; a `:transactionId` path segment is always read.
        if (!\array_key_exists(self::PARAM, $route->getParams()) || \str_contains($route->getPath(), ':' . self::PARAM)) {
            return;
        }

        if ($request->getQuery(self::PARAM) === null || $request->getPayload(self::PARAM) !== null) {
            return;
        }

        throw new Exception(
            Exception::GENERAL_ARGUMENT_INVALID,
            'Param "' . self::PARAM . '" must be sent in the request body for ' . $request->getMethod() . ' requests. It was sent in the query string, where it would be ignored and the operation applied immediately instead of being staged.',
        );
    }
}

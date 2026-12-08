<?php

namespace Appwrite\Platform\Modules\Functions\Http\Frameworks;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\Queries\FunctionFrameworks;
use Appwrite\Utopia\Response;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Order as OrderException;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Boolean;

class XList extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'listFunctionFrameworks';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/functions/frameworks')
            ->desc('List frameworks')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'frameworks',
                name: 'listFrameworks',
                description: <<<EOT
                List the web frameworks functions can run on this server, such as Express, with the runtimes each one supports.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_FUNCTION_FRAMEWORK_LIST,
                    )
                ]
            ))
            ->param('queries', [], new FunctionFrameworks(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', FunctionFrameworks::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->inject('response')
            ->callback($this->action(...));
    }

    /**
     * @param array<string> $queries
     */
    public function action(array $queries, bool $includeTotal, Response $response)
    {
        try {
            $queries = Query::parseQueries($queries);
        } catch (QueryException $error) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $error->getMessage());
        }

        $database = $this->database();

        $cursor = Query::getCursorQueries($queries, false);
        $cursor = \reset($cursor);

        if ($cursor !== false) {
            $frameworkId = $cursor->getValue();
            $cursorDocument = $database->getDocument('frameworks', $frameworkId);

            if ($cursorDocument->isEmpty()) {
                throw new Exception(Exception::GENERAL_CURSOR_NOT_FOUND, "Framework '{$frameworkId}' for the 'cursor' value not found.");
            }

            $cursor->setValue($cursorDocument);
        }

        try {
            $frameworks = $database->find('frameworks', $queries);
            $total = $includeTotal ? $database->count('frameworks', Query::groupByType($queries)->filters, APP_LIMIT_COUNT) : 0;
        } catch (OrderException $error) {
            throw new Exception(Exception::DATABASE_QUERY_ORDER_NULL, "The order attribute '{$error->getAttribute()}' had a null value. Cursor pagination requires all documents order attribute values are non-null.");
        }

        $response->dynamic(new Document([
            'total' => $total,
            'frameworks' => $frameworks,
        ]), Response::MODEL_FUNCTION_FRAMEWORK_LIST);
    }

    /**
     * The frameworks as documents of a database that lives in memory for this request.
     * Frameworks are configuration, not rows, and this way queries filter, order and page
     * them with the code that does it for every list read from a database. In configured
     * order, with only the runtimes this server enables.
     */
    private function database(): Database
    {
        $database = new Database(new Memory(), new Cache(new None()));
        $database
            ->setAuthorization(new Authorization())
            ->setDatabase('functions')
            ->setNamespace('functions');
        $database->create();
        // Nobody but this request reaches the database, so anyone may read it.
        $database->createCollection(Collection::create(
            id: 'frameworks',
            attributes: [
                ...FunctionFrameworks::attributes(),
                Attribute::string(key: 'entrypoint', size: 2048),
                Attribute::string(key: 'installCommand', size: 2048),
            ],
            permissions: [Permission::read(Role::any())],
            documentSecurity: false,
        ));

        $allowList = \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_FUNCTIONS_RUNTIMES', ''))));

        $frameworks = [];
        foreach (Config::getParam('functionFrameworks', []) as $framework) {
            $runtimes = $framework['runtimes'];
            if (!empty($allowList)) {
                $runtimes = \array_values(\array_filter(
                    $runtimes,
                    fn (string $runtime): bool => \in_array($runtime, $allowList, true)
                ));

                // A framework none of whose runtimes are enabled can't be picked.
                if (empty($runtimes)) {
                    continue;
                }
            }

            $frameworks[] = new Document([
                '$id' => $framework['key'],
                'key' => $framework['key'],
                'name' => $framework['name'],
                'runtimes' => $runtimes,
                'entrypoint' => $framework['entrypoint'],
                'installCommand' => $framework['installCommand'],
            ]);
        }
        $database->getAuthorization()->skip(fn () => $database->createDocuments('frameworks', $frameworks));

        return $database;
    }
}

<?php

namespace Appwrite\Platform\Modules\Alerts\Http\Monitors;

use Appwrite\Alert\Monitors as MonitorIds;
use Appwrite\Database\Searches;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Alerts\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\Queries\Monitors;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Order as OrderException;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Query\Cursor;
use Utopia\Platform\Scope\HTTP;
use Utopia\Query\Method as QueryMethod;
use Utopia\Validator\Boolean;

class XList extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'listMonitors';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/monitors')
            ->desc('List monitors')
            ->groups(['api', 'alerts'])
            ->label('scope', 'monitors.read')
            ->label('sdk', new Method(
                namespace: 'monitors',
                group: null,
                name: 'list',
                description: <<<EOT
                Get a list of the project's monitors of every type. Use queries to filter by type, resource, severity or status, and `Query.search('search', term)` to search monitor IDs, names, metrics and resources.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_MONITOR_LIST,
                    ),
                ]
            ))
            ->param('queries', [], new Monitors(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', Monitors::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->inject('response')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->inject('searches')
            ->callback($this->action(...));
    }

    /**
     * @param array<string> $queries
     */
    public function action(
        array $queries,
        bool $includeTotal,
        Response $response,
        Document $project,
        Database $dbForPlatform,
        Authorization $authorization,
        Searches $searches,
    ): void {
        try {
            $queries = Query::parseQueries($queries);
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        $queries = $this->chosenIds($queries);

        $projectInternalId = (string) $project->getSequence();
        $queries[] = Query::equal('projectInternalId', [$projectInternalId]);

        $cursor = Query::getCursorQueries($queries, false);
        $cursor = \reset($cursor);

        if ($cursor !== false) {
            $validator = new Cursor();
            if (!$validator->isValid($cursor)) {
                throw new Exception(Exception::GENERAL_QUERY_INVALID, $validator->getDescription());
            }

            $monitorId = $cursor->getValue();
            $cursorDocument = $authorization->skip(fn () => $dbForPlatform->getDocument('monitors', MonitorIds::id($projectInternalId, $monitorId)));

            if ($cursorDocument->isEmpty() || $cursorDocument->getAttribute('projectInternalId') !== $projectInternalId) {
                throw new Exception(Exception::GENERAL_CURSOR_NOT_FOUND, "Monitor '{$monitorId}' for the 'cursor' value not found.");
            }

            $cursor->setValue($cursorDocument);
        }

        $filterQueries = Query::groupByType($queries)->filters;

        try {
            [$monitors, $total] = $searches->run(
                $dbForPlatform,
                $queries,
                fn (): array => $authorization->skip(fn () => $dbForPlatform->find('monitors', $queries)),
                $includeTotal ? fn (): int => $authorization->skip(fn () => $dbForPlatform->count('monitors', $filterQueries, APP_LIMIT_COUNT)) : null,
            );
        } catch (OrderException $e) {
            throw new Exception(Exception::DATABASE_QUERY_ORDER_NULL, "The order attribute '{$e->getAttribute()}' had a null value. Cursor pagination requires all documents order attribute values are non-null.");
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        $response->dynamic(new Document([
            'monitors' => $monitors,
            'total' => $total,
        ]), Response::MODEL_MONITOR_LIST);
    }

    /**
     * Points queries on `$id` at the chosen `monitorId`, since `$id` is stored scoped to the project.
     *
     * @param array<Query> $queries
     * @return array<Query>
     */
    private function chosenIds(array $queries): array
    {
        return \array_map(function (Query $query): Query {
            $method = $query->getMethod();
            if ($method === QueryMethod::And || $method === QueryMethod::Or) {
                return (clone $query)->setValues($this->chosenIds($query->getValues()));
            }
            if ($query->getAttribute() === '$id') {
                return (clone $query)->setAttribute('monitorId');
            }

            return $query;
        }, $queries);
    }
}

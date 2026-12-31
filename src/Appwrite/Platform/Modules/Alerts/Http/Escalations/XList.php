<?php

namespace Appwrite\Platform\Modules\Alerts\Http\Escalations;

use Appwrite\Alert\Escalations as EscalationIds;
use Appwrite\Database\Searches;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\Queries\Escalations;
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
        return 'listEscalations';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/organization/escalations')
            ->desc('List escalations')
            ->groups(['api', 'organization', 'escalations'])
            ->label('scope', ['escalations.read', 'monitors.read'])
            ->label('sdk', new Method(
                namespace: 'organization',
                group: 'escalations',
                name: 'listEscalations',
                description: <<<EOT
                Get a list of your organization's escalations. Use `Query.search('search', term)` to search escalation IDs and names.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY, AuthType::ORGANIZATION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_ESCALATION_LIST,
                    ),
                ]
            ))
            ->param('queries', [], new Escalations(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', Escalations::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->inject('response')
            ->inject('team')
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
        Document $team,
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

        $teamInternalId = (string) $team->getSequence();
        $queries[] = Query::equal('teamInternalId', [$teamInternalId]);

        $cursor = Query::getCursorQueries($queries, false);
        $cursor = \reset($cursor);

        if ($cursor !== false) {
            $validator = new Cursor();
            if (!$validator->isValid($cursor)) {
                throw new Exception(Exception::GENERAL_QUERY_INVALID, $validator->getDescription());
            }

            $escalationId = $cursor->getValue();
            $cursorDocument = $authorization->skip(fn () => $dbForPlatform->getDocument('escalations', EscalationIds::id($teamInternalId, $escalationId)));

            if ($cursorDocument->isEmpty() || $cursorDocument->getAttribute('teamInternalId') !== $teamInternalId) {
                throw new Exception(Exception::GENERAL_CURSOR_NOT_FOUND, "Escalation '{$escalationId}' for the 'cursor' value not found.");
            }

            $cursor->setValue($cursorDocument);
        }

        $filterQueries = Query::groupByType($queries)->filters;

        try {
            [$escalations, $total] = $searches->run(
                $dbForPlatform,
                $queries,
                fn (): array => $authorization->skip(fn () => $dbForPlatform->find('escalations', $queries)),
                $includeTotal ? fn (): int => $authorization->skip(fn () => $dbForPlatform->count('escalations', $filterQueries, APP_LIMIT_COUNT)) : null,
            );
        } catch (OrderException $e) {
            throw new Exception(Exception::DATABASE_QUERY_ORDER_NULL, "The order attribute '{$e->getAttribute()}' had a null value. Cursor pagination requires all documents order attribute values are non-null.");
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        $response->dynamic(new Document([
            'escalations' => $escalations,
            'total' => $total,
        ]), Response::MODEL_ESCALATION_LIST);
    }

    /**
     * Points queries on `$id` at the chosen `escalationId`, since `$id` is stored scoped to the organization.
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
                return (clone $query)->setAttribute('escalationId');
            }

            return $query;
        }, $queries);
    }
}
